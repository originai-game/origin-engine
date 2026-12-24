//! The bindings of what the player sees and hears (CameraApi, RenderApi, AtmosphereApi, TerrainApi, VfxApi, VideoApi, AudioApi).
//! Expanded for a host by [`crate::host_bindings!`].

#[doc(hidden)]
#[macro_export]
macro_rules! __og_host_bindings_present {
    ($host:ty) => {
        impl $crate::host_impl::api::GroomApi for $host {
            fn og_groom_create(
                &self,
                world: u32,
                scalp: Option<Self::Bytes>,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_groom_create(
                    world,
                    scalp.as_deref(),
                    desc.as_deref(),
                ))
            }
            fn og_groom_step(
                &self,
                world: u32,
                geometry: f64,
                dt: f64,
                input: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_groom_step(
                    world,
                    geometry,
                    dt,
                    input.as_deref(),
                ))
            }
            fn og_groom_reset(
                &self,
                world: u32,
                geometry: f64,
                positions: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_groom_reset(
                    world,
                    geometry,
                    positions.as_deref(),
                ))
            }
            fn og_groom_fit(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_groom_fit(world, desc.as_deref()))
            }
            fn og_groom_guides(&self, world: u32, geometry: f64) -> Self::Bytes {
                $crate::host_impl::answer_f32s::<Self>($crate::og_groom_guides(world, geometry))
            }
        }

        impl $crate::host_impl::api::CameraApi for $host {
            fn og_camera_look_at(&self, world: u32, target: Self::Bytes) {
                $crate::og_camera_look_at(world, &target)
            }
            fn og_camera_world_to_screen(&self, world: u32, point: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_camera_world_to_screen(
                    world, &point,
                ))
            }
            fn og_camera_screen_to_ray(&self, world: u32, x: f64, y: f64) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_camera_screen_to_ray(world, x, y))
            }
            fn og_camera_screen_to_plane(
                &self,
                world: u32,
                x: f64,
                y: f64,
                plane_point: Self::Bytes,
                plane_normal: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_camera_screen_to_plane(
                    world,
                    x,
                    y,
                    &plane_point,
                    &plane_normal,
                ))
            }
            fn og_camera_screen_to_world2_d(
                &self,
                world: u32,
                x: f64,
                y: f64,
                z: Option<f64>,
            ) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_camera_screen_to_world_2d(
                    world, x, y, z,
                ))
            }
            fn og_camera_shake(&self, world: u32, trauma: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_camera_shake(world, trauma))
            }
            fn og_camera_punch(&self, world: u32, amount: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_camera_punch(world, amount))
            }
            fn og_camera_kick(
                &self,
                world: u32,
                direction: Self::Bytes,
                distance: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_camera_kick(
                    world, &direction, distance,
                ))
            }
        }

        impl $crate::host_impl::api::RenderApi for $host {
            fn og_render_shader_material(
                &self,
                world: u32,
                shader: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_shader_material(
                    world,
                    shader,
                    desc.as_deref(),
                ))
            }
            fn og_render_set_material_shader(
                &self,
                world: u32,
                material: f64,
                shader: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_set_material_shader(
                    world, material, &shader,
                ))
            }
            fn og_render_set_shader_param(
                &self,
                world: u32,
                material: f64,
                name: String,
                value: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_set_shader_param(
                    world, material, name, &value,
                ))
            }
            fn og_render_box_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_box_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_plane_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_plane_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_sphere_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_sphere_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_sprite_stack_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_sprite_stack_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_buffer_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_buffer_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_set_geometry_foliage(
                &self,
                world: u32,
                geometry: f64,
                desc: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_set_geometry_foliage(
                    world, geometry, &desc,
                ))
            }
            fn og_render_destroy_geometry(&self, world: u32, geometry: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_destroy_geometry(
                    world, geometry,
                ))
            }
            fn og_render_update_geometry(
                &self,
                world: u32,
                geometry: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_update_geometry(
                    world,
                    geometry,
                    desc.as_deref(),
                ))
            }
            fn og_render_geometry_info(&self, world: u32, geometry: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_geometry_info(
                    world, geometry,
                ))
            }
            fn og_render_cylinder_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_cylinder_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_cone_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_cone_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_capsule_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_capsule_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_torus_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_torus_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_ring_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_ring_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_circle_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_circle_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_tube_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_tube_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_shape_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_shape_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_extrude_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_extrude_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_lathe_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_lathe_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_polyhedron_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_polyhedron_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_rock_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_rock_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_icosahedron_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_icosahedron_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_dodecahedron_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_dodecahedron_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_octahedron_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_octahedron_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_tetrahedron_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_tetrahedron_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_sweep_geometry(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_sweep_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_csg_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_csg_geometry(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_merge_geometries(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_merge_geometries(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_lines(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_lines(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_points(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_points(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_raycast(
                &self,
                world: u32,
                ray: Self::Bytes,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_raycast(
                    world,
                    &ray,
                    desc.as_deref(),
                ))
            }
            fn og_render_light2d_at(
                &self,
                world: u32,
                point: Self::Bytes,
                layers: Option<u32>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_light2d_at(
                    world, &point, layers,
                ))
            }
            fn og_render_baked_lighting(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_render_baked_lighting(world))
            }
            fn og_render_sprite(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_sprite(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_measure_text(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_measure_text(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_standard_material(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_standard_material(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_destroy_material(&self, world: u32, material: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_destroy_material(
                    world, material,
                ))
            }
            fn og_render_update_material(
                &self,
                world: u32,
                material: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_update_material(
                    world,
                    material,
                    desc.as_deref(),
                ))
            }
            fn og_render_capabilities(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_render_capabilities(world))
            }
            fn og_render_render_target(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_render_target(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_render_destroy_render_target(&self, world: u32, target: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_destroy_render_target(
                    world, target,
                ))
            }
            fn og_render_set_post_param(
                &self,
                world: u32,
                post: f64,
                name: String,
                value: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_set_post_param(
                    world, post, name, &value,
                ))
            }
            fn og_render_post_errors(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_render_post_errors(world))
            }
            fn og_render_apply_look(&self, world: u32, look: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_apply_look(world, look))
            }

            fn og_render_apply_quality(&self, world: u32, preset: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_apply_quality(world, preset))
            }
            fn og_render_set_display(
                &self,
                world: u32,
                settings: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_set_display(
                    world,
                    settings.as_deref(),
                ))
            }

            fn og_render_reset_display(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_reset_display(world))
            }
            fn og_render_display(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_render_display(world))
            }
            fn og_render_look(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_render_look(world))
            }
            fn og_render_snap(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_snap(world, entity))
            }
            fn og_render_reveal(&self, world: u32, entity: f64, seconds: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_reveal(
                    world,
                    entity,
                    seconds as f32,
                ))
            }
            fn og_render_snap_camera(&self, world: u32) {
                $crate::og_render_snap_camera(world)
            }
            fn og_render_compile(&self, world: u32) {
                $crate::og_render_compile(world)
            }
            fn og_render_text(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_text(world, desc.as_deref()))
            }
            fn og_render_ribbon(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_render_ribbon(
                    world,
                    desc.as_deref(),
                ))
            }
        }

        impl $crate::host_impl::api::AtmosphereApi for $host {
            fn og_atmosphere_time_of_day(&self, world: u32) -> f64 {
                $crate::og_atmosphere_time_of_day(world)
            }
            fn og_atmosphere_season(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_atmosphere_season(world))
            }
            fn og_atmosphere_wind_at(&self, world: u32, point: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_atmosphere_wind_at(world, &point))
            }
            fn og_atmosphere_exposure_at(
                &self,
                world: u32,
                point: Self::Bytes,
                filter: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_atmosphere_exposure_at(
                    world,
                    &point,
                    filter.as_deref(),
                ))
            }
            fn og_atmosphere_cloud_form(&self, kind: String) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_atmosphere_cloud_form(kind))
            }
            fn og_atmosphere_cirrus_form(&self, kind: String) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_atmosphere_cirrus_form(kind))
            }
            fn og_atmosphere_weather_form(&self, kind: String) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_atmosphere_weather_form(kind))
            }
        }

        impl $crate::host_impl::api::TerrainApi for $host {
            fn og_terrain_stream(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_stream(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_terrain_stream_tiles(
                &self,
                world: u32,
                stream: f64,
                resident: Self::Bytes,
                centres: Self::Bytes,
                budget: u32,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_stream_tiles(
                    world, stream, &resident, &centres, budget,
                ))
            }
            fn og_terrain_load(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_load(world, path))
            }
            fn og_terrain_create(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_create(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_terrain_sample(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_sample(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_terrain_sample_grid(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_sample_grid(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_terrain_sample_points(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_sample_points(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_terrain_bounds(
                &self,
                world: u32,
                data: f64,
                origin: Option<Self::Bytes>,
                quaternion: Option<Self::Bytes>,
                scale: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_bounds(
                    world,
                    data,
                    origin.as_deref(),
                    quaternion.as_deref(),
                    scale.as_deref(),
                ))
            }
            fn og_terrain_edit(
                &self,
                world: u32,
                data: f64,
                brush: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_edit(
                    world,
                    data,
                    brush.as_deref(),
                ))
            }
            fn og_terrain_stamp(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_stamp(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_terrain_unstamp(&self, world: u32, data: f64, stamp: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_unstamp(world, data, stamp))
            }
            fn og_terrain_layer(&self, world: u32, data: f64, index: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_layer(world, data, index))
            }
            fn og_terrain_set_layer(
                &self,
                world: u32,
                data: f64,
                index: u32,
                layer: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_set_layer(
                    world,
                    data,
                    index,
                    layer.as_deref(),
                ))
            }
            fn og_terrain_set_holes(
                &self,
                world: u32,
                data: f64,
                holes: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_set_holes(
                    world, data, &holes,
                ))
            }
            fn og_terrain_destroy(&self, world: u32, data: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_destroy(world, data))
            }
            fn og_terrain_clear_edits(&self, world: u32, ground: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_clear_edits(world, ground))
            }
            fn og_terrain_create_instances(
                &self,
                world: u32,
                instances: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_create_instances(
                    world, &instances,
                ))
            }
            fn og_terrain_update_instances(
                &self,
                world: u32,
                set: f64,
                instances: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_update_instances(
                    world, set, &instances,
                ))
            }
            fn og_terrain_destroy_instances(&self, world: u32, set: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_destroy_instances(
                    world, set,
                ))
            }
            fn og_terrain_sites(
                &self,
                world: u32,
                data: f64,
                filter: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_sites(
                    world,
                    data,
                    filter.as_deref(),
                ))
            }
            fn og_terrain_nearest_site(
                &self,
                world: u32,
                data: f64,
                x: f64,
                z: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_nearest_site(
                    world, data, x as f32, z as f32,
                ))
            }
            fn og_terrain_roads(
                &self,
                world: u32,
                data: f64,
                filter: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_roads(
                    world,
                    data,
                    filter.as_deref(),
                ))
            }
            fn og_terrain_nearest_road(
                &self,
                world: u32,
                data: f64,
                x: f64,
                z: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_nearest_road(
                    world, data, x as f32, z as f32,
                ))
            }
            fn og_terrain_plots(
                &self,
                world: u32,
                data: f64,
                filter: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_plots(
                    world,
                    data,
                    filter.as_deref(),
                ))
            }
            fn og_terrain_plot_at(&self, world: u32, data: f64, x: f64, z: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_plot_at(
                    world, data, x as f32, z as f32,
                ))
            }
            fn og_terrain_portals(
                &self,
                world: u32,
                data: f64,
                filter: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_portals(
                    world,
                    data,
                    filter.as_deref(),
                ))
            }
            fn og_terrain_biome_at(&self, world: u32, data: f64, x: f64, z: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_terrain_biome_at(
                    world, data, x as f32, z as f32,
                ))
            }
        }

        impl $crate::host_impl::api::VfxApi for $host {
            fn og_vfx_spawn(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_vfx_spawn(world, desc.as_deref()))
            }
            fn og_vfx_select(&self, world: u32, asset: f64, layers: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_vfx_select(world, asset, &layers))
            }
            fn og_vfx_info(&self, world: u32, asset: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_vfx_info(world, asset))
            }
        }

        impl $crate::host_impl::api::VideoApi for $host {
            fn og_video_capabilities(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_video_capabilities(world))
            }
            fn og_video_set_quality(&self, world: u32, quality: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_video_set_quality(world, quality))
            }
            fn og_video_buffering(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_video_buffering(world))
            }
        }

        impl $crate::host_impl::api::AudioApi for $host {
            fn og_audio_play_feedback(
                &self,
                world: u32,
                sound: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_audio_play_feedback(
                    world,
                    sound,
                    desc.as_deref(),
                ))
            }
            fn og_audio_output_latency(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>(
                    $crate::og_audio_output_latency(world)
                        .map_err(|e| format!("{}: {}", e.code().as_str(), e.reason())),
                )
            }
            fn og_audio_create_sound(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_audio_create_sound(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_audio_synth(&self, desc: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_audio_synth(&desc))
            }
            fn og_audio_create_synth_sound(&self, world: u32, desc: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_audio_create_synth_sound(
                    world, &desc,
                ))
            }
            fn og_audio_create_stream(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_audio_create_stream(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_audio_create_live_synth(&self, world: u32, desc: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_audio_create_live_synth(
                    world, &desc,
                ))
            }
            fn og_audio_set_live_synth(
                &self,
                world: u32,
                sound: f64,
                params: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_audio_set_live_synth(
                    world,
                    sound,
                    params.as_deref(),
                ))
            }
            fn og_audio_destroy_sound(&self, world: u32, sound: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_audio_destroy_sound(world, sound))
            }
            fn og_audio_push_stream(
                &self,
                world: u32,
                sound: f64,
                samples: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_audio_push_stream(
                    world, sound, &samples,
                ))
            }
            fn og_audio_finish_stream(&self, world: u32, sound: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_audio_finish_stream(world, sound))
            }
            fn og_audio_viseme(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>(
                    $crate::og_audio_viseme(world, entity)
                        .map_err(|e| format!("{}: {}", e.code().as_str(), e.reason())),
                )
            }
            fn og_audio_mic_start(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_audio_mic_start(world))
            }
            fn og_audio_mic_stop(&self, world: u32) {
                $crate::og_audio_mic_stop(world)
            }
            fn og_audio_mic_read(&self, world: u32, max_samples: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_audio_mic_read(world, max_samples))
            }
        }
    };
}
