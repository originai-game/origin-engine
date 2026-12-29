//! The bindings of what a game loads and generates (LoadApi, StreamApi, ProcgenApi, SightApi).
//! Expanded for a host by [`crate::host_bindings!`].

#[doc(hidden)]
#[macro_export]
macro_rules! __og_host_bindings_assets {
    ($host:ty) => {
        impl $crate::host_impl::api::LoadApi for $host {
            fn og_load_field(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_field(world, path))
            }
            fn og_load_shader(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_shader(world, path))
            }
            fn og_load_ui_material(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_ui_material(world, path))
            }
            fn og_load_post(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_post(world, path))
            }
            fn og_load_texture(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_texture(world, path))
            }
            fn og_load_gltf(
                &self,
                world: u32,
                path: String,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_gltf(
                    world,
                    path,
                    desc.as_deref(),
                ))
            }
            fn og_load_scene(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_scene(world, path))
            }
            fn og_load_prefab(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_prefab(world, path))
            }
            fn og_load_progress(&self, world: u32, asset: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_progress(world, asset))
            }

            fn og_load_status(&self, world: u32, asset: f64) -> String {
                $crate::og_load_status(world, asset)
            }
            fn og_load_gltf_info(&self, world: u32, asset: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_gltf_info(world, asset))
            }
            fn og_load_bundle(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_bundle(world, path))
            }
            fn og_load_bundle_info(&self, world: u32, asset: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_bundle_info(world, asset))
            }
            fn og_load_default_bundle(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_default_bundle(world))
            }
            fn og_load_font(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_font(world, path))
            }
            fn og_load_font_info(&self, world: u32, font: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_font_info(world, font))
            }
            fn og_load_animation(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_animation(world, path))
            }
            fn og_load_animgraph(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_animgraph(world, path))
            }
            fn og_load_timeline(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_timeline(world, path))
            }
            fn og_load_vfx(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_vfx(world, path))
            }
            fn og_load_sound(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_sound(world, path))
            }
            fn og_load_sound_variants(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_sound_variants(world, path))
            }
            fn og_load_sound_info(&self, world: u32, sound: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_sound_info(world, sound))
            }
            fn og_load_video(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_video(world, path))
            }
            fn og_load_video_info(&self, world: u32, video: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_video_info(world, video))
            }
            fn og_load_error(&self, world: u32, asset: f64) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_load_error(world, asset))
            }
            fn og_load_lut(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_lut(world, path))
            }
            fn og_load_environment(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_environment(world, path))
            }
            fn og_load_environment_sun(
                &self,
                world: u32,
                map: f64,
                rotation: Option<f64>,
                intensity: Option<f64>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_environment_sun(
                    world,
                    map,
                    rotation.unwrap_or(0.0) as f32,
                    intensity.unwrap_or(1.0) as f32,
                ))
            }

            fn og_load_texture_array(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_texture_array(world, path))
            }
            fn og_load_emitter(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_emitter(world, path))
            }
            fn og_load_effect(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_effect(world, path))
            }
            fn og_load_look(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_look(world, path))
            }
            fn og_load_look_info(&self, world: u32, look: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_look_info(world, look))
            }
            fn og_load_palette(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_palette(world, path))
            }
            fn og_load_flipbook(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_flipbook(world, path))
            }

            fn og_load_rig2d(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_rig2d(world, path))
            }

            fn og_load_image_data(
                &self,
                world: u32,
                name: String,
                bytes: Self::Bytes,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_image_data(
                    world,
                    name,
                    <Self as $crate::host_impl::HostWire>::bytes_in(bytes),
                    desc.as_deref(),
                ))
            }

            fn og_load_image_pixels(
                &self,
                world: u32,
                name: String,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_image_pixels(
                    world,
                    name,
                    desc.as_deref(),
                ))
            }

            fn og_load_gltf_data(
                &self,
                world: u32,
                name: String,
                bytes: Self::Bytes,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_gltf_data(
                    world,
                    name,
                    <Self as $crate::host_impl::HostWire>::bytes_in(bytes),
                    desc.as_deref(),
                ))
            }

            fn og_load_environment_data(
                &self,
                world: u32,
                name: String,
                bytes: Self::Bytes,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_environment_data(
                    world,
                    name,
                    <Self as $crate::host_impl::HostWire>::bytes_in(bytes),
                    desc.as_deref(),
                ))
            }

            fn og_load_environment_info(&self, world: u32, asset: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_environment_info(world, asset))
            }

            fn og_load_release(&self, world: u32, asset: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_release(world, asset))
            }

            fn og_load_image_info(&self, world: u32, asset: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_image_info(world, asset))
            }

            fn og_load_data(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_data(world, desc.as_deref()))
            }

            fn og_load_data_json(&self, world: u32, asset: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_data_json(world, asset))
            }

            fn og_load_data_bytes(&self, world: u32, asset: f64) -> Self::Bytes {
                $crate::host_impl::answer_bytes::<Self>($crate::og_load_data_bytes(world, asset))
            }

            fn og_load_pack(&self, world: u32, entry: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_pack(world, entry.as_deref()))
            }

            fn og_load_completions(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_load_completions(world))
            }

            fn og_load_replay_completions(
                &self,
                world: u32,
                completions: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_replay_completions(
                    world,
                    &completions,
                ))
            }

            fn og_load_rig(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_rig(world, path))
            }
            fn og_load_tilemap(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_load_tilemap(world, path))
            }
        }

        impl $crate::host_impl::api::StreamApi for $host {
            fn og_stream_status(&self, world: u32, group: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_stream_status(world, group))
            }
            fn og_stream_request(&self, world: u32, group: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_stream_request(world, group))
            }
            fn og_stream_release(&self, world: u32, group: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_stream_release(world, group))
            }
            fn og_stream_budget(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_stream_budget(world))
            }
            fn og_stream_set_budget(&self, world: u32, bytes: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_stream_set_budget(world, bytes))
            }
        }

        impl $crate::host_impl::api::SceneApi for $host {
            fn og_scene_preload(&self, world: u32, scene: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_scene_preload(world, scene))
            }
            fn og_scene_progress(&self, world: u32, scene: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_scene_progress(world, scene))
            }
            fn og_scene_release(&self, world: u32, scene: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_scene_release(world, scene))
            }
            fn og_scene_change(&self, world: u32, scene: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_scene_change(world, scene))
            }
            fn og_scene_current(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_scene_current(world))
            }
        }

        impl $crate::host_impl::api::LoadingApi for $host {
            fn og_loading_stage(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_loading_stage(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_loading_done(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_loading_done(world))
            }
            fn og_loading_idle(&self, world: u32) -> bool {
                $crate::og_loading_idle(world)
            }
            fn og_loading_status(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_loading_status(world))
            }
        }

        impl $crate::host_impl::api::SightApi for $host {
            fn og_sight_visible(&self, world: u32, team: u32, point: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_sight_visible(world, team, &point))
            }
            fn og_sight_explored(&self, world: u32, team: u32, point: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_sight_explored(world, team, &point))
            }
            fn og_sight_reveal(
                &self,
                world: u32,
                team: u32,
                point: Self::Bytes,
                radius: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_sight_reveal(
                    world, team, &point, radius,
                ))
            }
            fn og_sight_forget(&self, world: u32, team: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_sight_forget(world, team))
            }
        }

        impl $crate::host_impl::api::ProcgenApi for $host {
            fn og_procgen_noise(&self, desc: Self::Bytes, x: f64, y: f64, z: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_noise(&desc, x, y, z))
            }
            fn og_procgen_noise_grad(
                &self,
                desc: Self::Bytes,
                x: f64,
                y: f64,
                z: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_noise_grad(&desc, x, y, z))
            }
            fn og_procgen_curl_noise(
                &self,
                desc: Self::Bytes,
                x: f64,
                y: f64,
                z: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_curl_noise(&desc, x, y, z))
            }
            fn og_procgen_worley(
                &self,
                seed: u32,
                x: f64,
                y: f64,
                z: f64,
                three_d: bool,
                sites: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_worley(
                    seed,
                    x,
                    y,
                    z,
                    three_d,
                    sites.as_deref(),
                ))
            }
            fn og_procgen_noise_grid(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer_f32s::<Self>($crate::og_procgen_noise_grid(
                    desc.as_deref(),
                ))
            }
            fn og_procgen_poisson_disk(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_poisson_disk(
                    desc.as_deref(),
                ))
            }
            fn og_procgen_place(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_place(desc.as_deref()))
            }
            fn og_procgen_bsp(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_bsp(desc.as_deref()))
            }
            fn og_procgen_wfc(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_wfc(desc.as_deref()))
            }
            fn og_procgen_caves(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_caves(desc.as_deref()))
            }
            fn og_procgen_room_graph(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_room_graph(desc.as_deref()))
            }
            fn og_procgen_wfc_overlap(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_wfc_overlap(
                    desc.as_deref(),
                ))
            }
            fn og_procgen_coat(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_coat(desc.as_deref()))
            }
            fn og_procgen_creature(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_creature(desc.as_deref()))
            }
            fn og_procgen_prop(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_prop(desc.as_deref()))
            }
            fn og_procgen_outcrop(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_outcrop(desc.as_deref()))
            }
            fn og_procgen_riparian(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_riparian(desc.as_deref()))
            }
            fn og_procgen_riverbed(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_riverbed(desc.as_deref()))
            }
            fn og_procgen_weathering(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_weathering(desc.as_deref()))
            }
            fn og_procgen_climb(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_climb(desc.as_deref()))
            }
            fn og_procgen_succession(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_succession(desc.as_deref()))
            }
            fn og_procgen_litter(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_litter(desc.as_deref()))
            }
            fn og_procgen_dress(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_dress(desc.as_deref()))
            }
            fn og_procgen_gear(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_gear(desc.as_deref()))
            }
            fn og_procgen_machine(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_machine(desc.as_deref()))
            }
            fn og_procgen_pipes(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_pipes(desc.as_deref()))
            }
            fn og_procgen_arch(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_arch(desc.as_deref()))
            }
            fn og_procgen_basin(
                &self,
                desc: Option<Self::Bytes>,
                heights: Option<Self::Bytes>,
                preserve: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_basin(
                    desc.as_deref(),
                    heights.as_deref(),
                    preserve.as_deref(),
                ))
            }
            fn og_procgen_heightmap(
                &self,
                desc: Option<Self::Bytes>,
                heights: Option<Self::Bytes>,
                preserve: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_heightmap(
                    desc.as_deref(),
                    heights.as_deref(),
                    preserve.as_deref(),
                ))
            }
            fn og_procgen_terrain_tile(
                &self,
                desc: Self::Bytes,
                x: i32,
                z: i32,
                heights: Option<Self::Bytes>,
                preserve: Option<Self::Bytes>,
                halo: Option<u32>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_terrain_tile(
                    &desc,
                    x,
                    z,
                    heights.as_deref(),
                    preserve.as_deref(),
                    halo,
                ))
            }
            fn og_procgen_terrain_volume(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_terrain_volume(
                    desc.as_deref(),
                ))
            }
            fn og_procgen_spline_conform(
                &self,
                desc: Option<Self::Bytes>,
                section: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_spline_conform(
                    desc.as_deref(),
                    section.as_deref(),
                ))
            }
            fn og_procgen_spline_along(
                &self,
                desc: Option<Self::Bytes>,
                along: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_spline_along(
                    desc.as_deref(),
                    along.as_deref(),
                ))
            }
            fn og_procgen_spline_ribbon(
                &self,
                desc: Option<Self::Bytes>,
                ribbon: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_spline_ribbon(
                    desc.as_deref(),
                    ribbon.as_deref(),
                ))
            }
            fn og_procgen_building(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_building(desc.as_deref()))
            }
            fn og_procgen_building_later(
                &self,
                world: u32,
                desc: Self::Bytes,
                delay_ticks: u32,
            ) -> Self::Bytes {
                Self::bytes_out($crate::og_procgen_building_later(world, &desc, delay_ticks))
            }
            fn og_procgen_modular(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_modular(desc.as_deref()))
            }
            fn og_procgen_plant(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_plant(desc.as_deref()))
            }
            fn og_procgen_ground_relief(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer_f32s::<Self>($crate::og_procgen_ground_relief(
                    desc.as_deref(),
                ))
            }
            fn og_procgen_surface(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_surface(desc.as_deref()))
            }
            fn og_procgen_landscape(
                &self,
                desc: Option<Self::Bytes>,
                heights: Option<Self::Bytes>,
                preserve: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_landscape(
                    desc.as_deref(),
                    heights.as_deref(),
                    preserve.as_deref(),
                ))
            }
            fn og_procgen_grass_tufts(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_grass_tufts(
                    desc.as_deref(),
                ))
            }
            fn og_procgen_herb_cards(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_herb_cards(desc.as_deref()))
            }
            fn og_procgen_gravel(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_gravel(desc.as_deref()))
            }
            fn og_procgen_bark_relief(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_bark_relief(
                    desc.as_deref(),
                ))
            }
            fn og_procgen_fracture(&self, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_procgen_fracture(desc.as_deref()))
            }
        }

        impl $crate::host_impl::api::TableApi for $host {
            fn og_table_load(&self, world: u32, path: String, schema: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_table_load(world, path, schema))
            }
            fn og_table_replace(
                &self,
                world: u32,
                path: String,
                data: Self::Bytes,
                schema: String,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_table_replace(
                    world, path, &data, schema,
                ))
            }
            fn og_table_row(&self, world: u32, table: String, id: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_table_row(world, table, id))
            }
            fn og_table_rows(&self, world: u32, table: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_table_rows(world, table))
            }
            fn og_table_get(&self, world: u32, row: f64, schema: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_table_get(world, row, schema))
            }
            fn og_table_name(&self, world: u32, row: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_table_name(world, row))
            }
            fn og_table_missing(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_table_missing(world))
            }
        }
    };
}
