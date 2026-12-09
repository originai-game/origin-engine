//! The platform's bindings (PlatformApi, NetApi).
//! Expanded for a host by [`crate::host_bindings!`].

#[doc(hidden)]
#[macro_export]
macro_rules! __og_host_bindings_platform {
    ($host:ty) => {
        impl $crate::host_impl::api::PlatformApi for $host {
            fn og_platform_store_get(&self, world: u32, key: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_store_get(world, key))
            }
            fn og_platform_catalog_head(&self, world: u32, catalog: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_catalog_head(
                    world, catalog,
                ))
            }
            fn og_platform_store_set(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_store_set(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_platform_store_list(&self, world: u32) -> u32 {
                $crate::og_platform_store_list(world)
            }
            fn og_platform_leaderboard_submit(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_leaderboard_submit(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_platform_leaderboard_top(&self, world: u32, desc: Option<Self::Bytes>) -> u32 {
                $crate::og_platform_leaderboard_top(world, desc.as_deref())
            }
            fn og_platform_leaderboard_around(&self, world: u32, desc: Option<Self::Bytes>) -> u32 {
                $crate::og_platform_leaderboard_around(world, desc.as_deref())
            }
            fn og_platform_telemetry(
                &self,
                world: u32,
                name: String,
                attrs: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_telemetry(
                    world,
                    name,
                    attrs.as_deref(),
                ))
            }
            fn og_platform_call_extension(
                &self,
                world: u32,
                name: String,
                payload: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_call_extension(
                    world,
                    name,
                    payload.as_deref(),
                ))
            }
            fn og_platform_extensions(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_platform_extensions(world))
            }
            fn og_platform_load_settings(&self, world: u32) -> u32 {
                $crate::og_platform_load_settings(world)
            }
            fn og_platform_save_settings(&self, world: u32, value: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_save_settings(
                    world, &value,
                ))
            }
            fn og_platform_save_slot(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_save_slot(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_platform_load_slot(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_load_slot(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_platform_products(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_products(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_platform_purchase(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_purchase(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_platform_entitlements(&self, world: u32) -> u32 {
                $crate::og_platform_entitlements(world)
            }
            fn og_platform_consume(&self, world: u32, purchase: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_consume(world, purchase))
            }
            fn og_platform_grant(&self, world: u32, purchase: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_grant(world, purchase))
            }
            fn og_platform_granted(&self, world: u32, purchase: String) -> bool {
                $crate::og_platform_granted(world, purchase)
            }
            fn og_platform_ad_ready(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_ad_ready(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_platform_show_ad(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_show_ad(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_platform_achievement_unlock(&self, world: u32, id: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_achievement_unlock(
                    world, id,
                ))
            }
            fn og_platform_achievement_progress(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_achievement_progress(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_platform_achievements(&self, world: u32) -> u32 {
                $crate::og_platform_achievements(world)
            }
            fn og_platform_player(&self, world: u32) -> u32 {
                $crate::og_platform_player(world)
            }
            fn og_platform_friends(&self, world: u32, desc: Option<Self::Bytes>) -> u32 {
                $crate::og_platform_friends(world, desc.as_deref())
            }
            fn og_platform_invite_send(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_invite_send(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_platform_invites(&self, world: u32) -> u32 {
                $crate::og_platform_invites(world)
            }
            fn og_platform_share(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_share(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_platform_supports(&self, world: u32, method: String) -> bool {
                $crate::og_platform_supports(world, method)
            }
            fn og_platform_notice(&self, world: u32, notice: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_platform_notice(world, notice))
            }
            fn og_platform_result(&self, world: u32, request: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_platform_result(world, request))
            }
            fn og_platform_info(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_platform_info(world))
            }
            fn og_platform_journal(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_platform_journal(world))
            }
            fn og_platform_now(&self, world: u32) -> f64 {
                $crate::og_platform_now(world)
            }
            fn og_platform_room_create(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_room_create(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_platform_quick_play(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_quick_play(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_platform_room_join(&self, world: u32, room: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_room_join(world, room))
            }
            fn og_platform_room_leave(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_room_leave(world))
            }
            fn og_platform_room_send(
                &self,
                world: u32,
                data: Self::Bytes,
                to: Option<u32>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_platform_room_send(
                    world, &data, to,
                ))
            }
            fn og_platform_room_peers(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_platform_room_peers(world))
            }
            fn og_platform_room_info(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_platform_room_info(world))
            }
            fn og_platform_room_message(&self, world: u32, message: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_platform_room_message(
                    world, message,
                ))
            }
            fn og_platform_chunk_data(&self, world: u32, request: u32, seq: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_platform_chunk_data(
                    world, request, seq,
                ))
            }
            fn og_platform_set_journal_enabled(&self, world: u32, enabled: bool) {
                $crate::og_platform_set_journal_enabled(world, enabled)
            }
            fn og_platform_commit_lockstep(&self, world: u32, request: u32) {
                $crate::og_platform_commit_lockstep(world, request)
            }
        }

        impl $crate::host_impl::api::SharedApi for $host {
            fn og_shared_shape(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_shared_shape(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_shared_join(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_shared_join(world, desc.as_deref()))
            }
            fn og_shared_leave(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_shared_leave(world))
            }
            fn og_shared_teleport(&self, world: u32, position: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_shared_teleport(world, &position))
            }
            fn og_shared_send(
                &self,
                world: u32,
                component: String,
                value: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_shared_send(
                    world, component, &value,
                ))
            }
            fn og_shared_events(&self, world: u32, component: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_shared_events(world, component))
            }
            fn og_shared_put(
                &self,
                world: u32,
                key: String,
                component: String,
                value: Self::Bytes,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_shared_put(
                    world,
                    key,
                    component,
                    &value,
                    desc.as_deref(),
                ))
            }
            fn og_shared_remove(
                &self,
                world: u32,
                key: String,
                expect: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_shared_remove(world, key, &expect))
            }
            fn og_shared_object(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_shared_object(world, entity))
            }
            fn og_shared_remote(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_shared_remote(world, entity))
            }
            fn og_shared_status(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_shared_status(world))
            }
        }

        impl $crate::host_impl::api::NetApi for $host {
            fn og_net_submit(&self, world: u32, input: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_net_submit(world, input.as_deref()))
            }
            fn og_net_shape(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_net_shape(world, desc.as_deref()))
            }
            fn og_net_submit_input(
                &self,
                world: u32,
                component: String,
                value: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_net_submit_input(
                    world, component, &value,
                ))
            }
            fn og_net_command(
                &self,
                world: u32,
                component: String,
                value: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_net_command(
                    world, component, &value,
                ))
            }
            fn og_net_commands(&self, world: u32, component: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_net_commands(world, component))
            }
            fn og_net_status(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_net_status(world))
            }
            fn og_net_hash(&self, world: u32) -> String {
                $crate::og_net_hash(world)
            }
            fn og_net_resimulating(&self, world: u32) -> bool {
                $crate::og_net_resimulating(world)
            }
            fn og_net_final_hash(&self, world: u32, tick: f64) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_net_final_hash(world, tick))
            }
        }

        impl $crate::host_impl::api::ServerApi for $host {
            fn og_server_query(
                &self,
                world: u32,
                method: String,
                args: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_server_query(
                    world,
                    method,
                    args.as_deref(),
                ))
            }
            fn og_server_mutate(
                &self,
                world: u32,
                method: String,
                args: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_server_mutate(
                    world,
                    method,
                    args.as_deref(),
                ))
            }
            fn og_server_action(
                &self,
                world: u32,
                method: String,
                args: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_server_action(
                    world,
                    method,
                    args.as_deref(),
                ))
            }
            fn og_server_result(&self, world: u32, request: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_server_result(world, request))
            }
            fn og_server_notice(&self, world: u32, notice: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_server_notice(world, notice))
            }
            fn og_server_info(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_server_info(world))
            }
        }
    };
}
