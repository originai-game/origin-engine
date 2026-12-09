//! The story's bindings (StoryApi, FlowApi).
//! Expanded for a host by [`crate::host_bindings!`].

#[doc(hidden)]
#[macro_export]
macro_rules! __og_host_bindings_story {
    ($host:ty) => {
        impl $crate::host_impl::api::StoryApi for $host {
            fn og_story_set_saliency(&self, world: u32, strategy: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_story_set_saliency(world, strategy))
            }
            fn og_story_bark(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_story_bark(world, desc.as_deref()))
            }
            fn og_story_ambient(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_story_ambient(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_story_say(
                &self,
                world: u32,
                conversation: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_story_say(
                    world,
                    conversation,
                    desc.as_deref(),
                ))
            }
            fn og_story_say_bark(
                &self,
                world: u32,
                entity: f64,
                text: String,
                duration_ticks: Option<u32>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_story_say_bark(
                    world,
                    entity,
                    text,
                    duration_ticks,
                ))
            }
            fn og_story_respond(&self, world: u32, speaker: f64, concept: String) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_story_respond(
                    world, speaker, concept,
                ))
            }
            fn og_story_barks(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_story_barks(world))
            }
            fn og_story_load(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_story_load(world, path))
            }
            fn og_story_start(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_story_start(world, desc.as_deref()))
            }
            fn og_story_view(&self, world: u32, conversation: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_story_view(world, conversation))
            }
            fn og_story_graph(&self, world: u32, dialogue: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_story_graph(world, dialogue))
            }
            fn og_story_history(&self, world: u32, conversation: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_story_history(world, conversation))
            }
            fn og_story_conversations(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_story_conversations(world))
            }
            fn og_story_advance(&self, world: u32, conversation: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_story_advance(world, conversation))
            }
            fn og_story_choose(&self, world: u32, conversation: u32, index: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_story_choose(
                    world,
                    conversation,
                    index,
                ))
            }
            fn og_story_stop(&self, world: u32, conversation: u32) -> bool {
                $crate::og_story_stop(world, conversation)
            }
            fn og_story_get(&self, world: u32, name: String) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_story_get(world, name))
            }
            fn og_story_set(&self, world: u32, name: String, value: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_story_set(world, name, &value))
            }
            fn og_story_reset(&self, world: u32) {
                $crate::og_story_reset(world)
            }
            fn og_story_start_quest(&self, world: u32, id: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_story_start_quest(world, id))
            }
            fn og_story_progress(
                &self,
                world: u32,
                quest: String,
                objective: String,
                amount: Option<u32>,
            ) -> bool {
                $crate::og_story_progress(world, quest, objective, amount)
            }
            fn og_story_set_stage(&self, world: u32, quest: String, stage: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_story_set_stage(
                    world, quest, stage,
                ))
            }
            fn og_story_complete_quest(&self, world: u32, quest: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_story_complete_quest(world, quest))
            }
            fn og_story_fail_quest(&self, world: u32, quest: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_story_fail_quest(world, quest))
            }
            fn og_story_quest(&self, world: u32, id: String) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_story_quest(world, id))
            }
            fn og_story_quests(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_story_quests(world))
            }
            fn og_story_track(&self, world: u32, id: String, on: bool) -> bool {
                $crate::og_story_track(world, id, on)
            }
            fn og_story_mark_seen(&self, world: u32, id: String) -> bool {
                $crate::og_story_mark_seen(world, id)
            }
            fn og_story_mark(&self, world: u32, id: String, desc: Option<Self::Bytes>) -> bool {
                $crate::og_story_mark(world, id, desc.as_deref())
            }
        }
        impl $crate::host_impl::api::FlowApi for $host {
            fn og_flow_load(&self, world: u32, dialogue: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_load(world, dialogue))
            }
            fn og_flow_start(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_start(world, desc.as_deref()))
            }
            fn og_flow_current(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_flow_current(world))
            }
            fn og_flow_view(&self, world: u32, flow: f64) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_flow_view(world, flow))
            }
            fn og_flow_choose(&self, world: u32, flow: f64, index: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_choose(world, flow, index))
            }
            fn og_flow_play(&self, world: u32, flow: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_play(world, flow))
            }
            fn og_flow_pause(&self, world: u32, flow: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_pause(world, flow))
            }
            fn og_flow_set_speed(&self, world: u32, flow: f64, speed: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_set_speed(world, flow, speed))
            }
            fn og_flow_set_fit(&self, world: u32, flow: f64, fit: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_set_fit(world, flow, fit))
            }
            fn og_flow_seek(&self, world: u32, flow: f64, time: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_seek(world, flow, time))
            }
            fn og_flow_inspect(&self, world: u32, flow: f64, hotspot: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_inspect(world, flow, hotspot))
            }
            fn og_flow_gesture(
                &self,
                world: u32,
                flow: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_gesture(
                    world,
                    flow,
                    desc.as_deref(),
                ))
            }
            fn og_flow_set_music(
                &self,
                world: u32,
                flow: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_set_music(
                    world,
                    flow,
                    desc.as_deref(),
                ))
            }
            fn og_flow_history(&self, world: u32, flow: f64) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_flow_history(world, flow))
            }
            fn og_flow_checkpoint(&self, world: u32, flow: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_checkpoint(world, flow))
            }
            fn og_flow_jump(
                &self,
                world: u32,
                flow: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_jump(
                    world,
                    flow,
                    desc.as_deref(),
                ))
            }
            fn og_flow_skip(&self, world: u32, flow: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_skip(world, flow))
            }
            fn og_flow_chart(&self, world: u32, dialogue: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_chart(world, dialogue))
            }
            fn og_flow_advance(
                &self,
                world: u32,
                flow: f64,
                outcome: Option<String>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_advance(world, flow, outcome))
            }
            fn og_flow_stop(&self, world: u32, flow: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_flow_stop(world, flow))
            }
        }
    };
}
