// Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate.
//! The napi exports of every binding symbol, under their snake_case
//! names: each calls the host's implementation of its `og_api::host` trait.

#![allow(clippy::too_many_arguments)]

use crate::NodeHost as Host;
use napi::Env;
use napi_derive::napi;
use og_api::host::*;

#[napi(js_name = "og_host_set_dispatcher")]
pub fn og_host_set_dispatcher(env: Env, dispatcher: crate::NodeFunction) {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_host_set_dispatcher(&Host, dispatcher)
}

#[napi(js_name = "og_host_shared")]
pub fn og_host_shared(env: Env) -> crate::NodeShared {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_host_shared(&Host)
}

#[napi(js_name = "og_engine_create")]
pub fn og_engine_create(env: Env, game: u32, options: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_create(&Host, game, options)
}

#[napi(js_name = "og_engine_destroy")]
pub fn og_engine_destroy(env: Env, engine: u32) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_destroy(&Host, engine)
}

#[napi(js_name = "og_engine_advance")]
pub fn og_engine_advance(env: Env, engine: u32, steps: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_advance(&Host, engine, steps)
}

#[napi(js_name = "og_engine_command")]
pub fn og_engine_command(env: Env, engine: u32, action: String, args: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_command(&Host, engine, action, args)
}

#[napi(js_name = "og_engine_frame")]
pub fn og_engine_frame(env: Env, engine: u32, elapsed_ms: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_frame(&Host, engine, elapsed_ms)
}

#[napi(js_name = "og_host_begin_bundle")]
pub fn og_host_begin_bundle(env: Env) {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_host_begin_bundle(&Host)
}

#[napi(js_name = "og_engine_call")]
pub fn og_engine_call(env: Env, engine: u32, frame: String) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_call(&Host, engine, frame)
}

#[napi(js_name = "og_engine_take_outputs")]
pub fn og_engine_take_outputs(env: Env, engine: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_take_outputs(&Host, engine)
}

#[napi(js_name = "og_engine_take_log")]
pub fn og_engine_take_log(env: Env, engine: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_take_log(&Host, engine)
}

#[napi(js_name = "og_engine_write_resource")]
pub fn og_engine_write_resource(env: Env, world: u32, resource: String, value: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_write_resource(&Host, world, resource, value)
}

#[napi(js_name = "og_engine_resource_layout")]
pub fn og_engine_resource_layout(env: Env, world: u32, resource: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_resource_layout(&Host, world, resource)
}

#[napi(js_name = "og_engine_read_resource")]
pub fn og_engine_read_resource(env: Env, world: u32, resource: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_read_resource(&Host, world, resource)
}

#[napi(js_name = "og_engine_write_resource_bytes")]
pub fn og_engine_write_resource_bytes(env: Env, world: u32, resource: String, bytes: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_write_resource_bytes(&Host, world, resource, bytes)
}

#[napi(js_name = "og_engine_component_id")]
pub fn og_engine_component_id(env: Env, world: u32, component: String) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_component_id(&Host, world, component)
}

#[napi(js_name = "og_engine_component_layout")]
pub fn og_engine_component_layout(env: Env, world: u32, component: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_component_layout(&Host, world, component)
}

#[napi(js_name = "og_engine_read_component")]
pub fn og_engine_read_component(env: Env, world: u32, entity: f64, component: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_read_component(&Host, world, entity, component)
}

#[napi(js_name = "og_engine_write_component")]
pub fn og_engine_write_component(env: Env, world: u32, entity: f64, component: u32, epoch: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_write_component(&Host, world, entity, component, epoch)
}

#[napi(js_name = "og_engine_query_archetypes")]
pub fn og_engine_query_archetypes(env: Env, query: u32, from: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_query_archetypes(&Host, query, from)
}

#[napi(js_name = "og_engine_view_column")]
pub fn og_engine_view_column(env: Env, view: u32, component: u32) -> crate::NodeViews {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_view_column(&Host, view, component)
}

#[napi(js_name = "og_engine_view_add_scaled")]
pub fn og_engine_view_add_scaled(env: Env, view: u32, target: u32, target_field: u32, source: u32, source_field: u32, scale: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_view_add_scaled(&Host, view, target, target_field, source, source_field, scale)
}

#[napi(js_name = "og_engine_ui_patch")]
pub fn og_engine_ui_patch(env: Env, world: u32, bytes: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_ui_patch(&Host, world, bytes)
}

#[napi(js_name = "og_engine_inspector_panel")]
pub fn og_engine_inspector_panel(env: Env, engine: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_inspector_panel(&Host, engine)
}

#[napi(js_name = "og_engine_inspector_event")]
pub fn og_engine_inspector_event(env: Env, engine: u32, event: crate::NodeBytes) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_inspector_event(&Host, engine, event)
}

#[napi(js_name = "og_platform_take")]
pub fn og_platform_take(env: Env, engine: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_platform_take(&Host, engine)
}

#[napi(js_name = "og_platform_answer")]
pub fn og_platform_answer(env: Env, engine: u32, request: u32, answer: crate::NodeBytes) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_platform_answer(&Host, engine, request, answer)
}

#[napi(js_name = "og_platform_set_host")]
pub fn og_platform_set_host(env: Env, engine: u32, info: crate::NodeBytes) {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_platform_set_host(&Host, engine, info)
}

#[napi(js_name = "og_platform_notify")]
pub fn og_platform_notify(env: Env, engine: u32, notice: crate::NodeBytes) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_platform_notify(&Host, engine, notice)
}

#[napi(js_name = "og_server_take")]
pub fn og_server_take(env: Env, engine: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_server_take(&Host, engine)
}

#[napi(js_name = "og_server_answer")]
pub fn og_server_answer(env: Env, engine: u32, request: u32, answer: crate::NodeBytes) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_server_answer(&Host, engine, request, answer)
}

#[napi(js_name = "og_server_set_host")]
pub fn og_server_set_host(env: Env, engine: u32, info: crate::NodeBytes) {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_server_set_host(&Host, engine, info)
}

#[napi(js_name = "og_server_notify")]
pub fn og_server_notify(env: Env, engine: u32, notice: crate::NodeBytes) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_server_notify(&Host, engine, notice)
}

#[napi(js_name = "og_room_take")]
pub fn og_room_take(env: Env, engine: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_room_take(&Host, engine)
}

#[napi(js_name = "og_room_deliver")]
pub fn og_room_deliver(env: Env, engine: u32, event: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_room_deliver(&Host, engine, event)
}

#[napi(js_name = "og_room_set_host")]
pub fn og_room_set_host(env: Env, engine: u32, info: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_room_set_host(&Host, engine, info)
}

#[napi(js_name = "og_shared_take")]
pub fn og_shared_take(env: Env, engine: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_shared_take(&Host, engine)
}

#[napi(js_name = "og_shared_deliver")]
pub fn og_shared_deliver(env: Env, engine: u32, event: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_shared_deliver(&Host, engine, event)
}

#[napi(js_name = "og_engine_set_content")]
pub fn og_engine_set_content(env: Env, engine: u32, base: String) {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_set_content(&Host, engine, base)
}

#[napi(js_name = "og_engine_trace")]
pub fn og_engine_trace(env: Env, engine: u32, on: bool) {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_trace(&Host, engine, on)
}

#[napi(js_name = "og_engine_trace_take")]
pub fn og_engine_trace_take(env: Env, engine: u32, last: bool) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_trace_take(&Host, engine, last)
}

#[napi(js_name = "og_engine_perf")]
pub fn og_engine_perf(env: Env, engine: u32, on: bool) {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_perf(&Host, engine, on)
}

#[napi(js_name = "og_engine_perf_report")]
pub fn og_engine_perf_report(env: Env, engine: u32, budgets: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_perf_report(&Host, engine, budgets)
}

#[napi(js_name = "og_engine_perf_frames")]
pub fn og_engine_perf_frames(env: Env, engine: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Lifecycle>::og_engine_perf_frames(&Host, engine)
}

#[napi(js_name = "og_present_frame")]
pub fn og_present_frame(env: Env, engine: u32, now_ms: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as Present>::og_present_frame(&Host, engine, now_ms)
}

#[napi(js_name = "og_present_resume")]
pub fn og_present_resume(env: Env, engine: u32) {
    let _env = crate::EnvScope::enter(&env);
    <Host as Present>::og_present_resume(&Host, engine)
}

#[napi(js_name = "og_present_refresh")]
pub fn og_present_refresh(env: Env, engine: u32, hz: f64) {
    let _env = crate::EnvScope::enter(&env);
    <Host as Present>::og_present_refresh(&Host, engine, hz)
}

#[napi(js_name = "og_present_fullscreen")]
pub fn og_present_fullscreen(env: Env, engine: u32, on: bool) {
    let _env = crate::EnvScope::enter(&env);
    <Host as Present>::og_present_fullscreen(&Host, engine, on)
}

#[napi(js_name = "og_reflect_define_component")]
pub fn og_reflect_define_component(env: Env, name: String, fields: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ReflectApi>::og_reflect_define_component(&Host, name, fields)
}

#[napi(js_name = "og_reflect_define_resource")]
pub fn og_reflect_define_resource(env: Env, name: String, fields: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ReflectApi>::og_reflect_define_resource(&Host, name, fields)
}

#[napi(js_name = "og_reflect_define_event")]
pub fn og_reflect_define_event(env: Env, name: String, fields: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ReflectApi>::og_reflect_define_event(&Host, name, fields)
}

#[napi(js_name = "og_save_edit_get_version")]
pub fn og_save_edit_get_version(env: Env, save_edit: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_save_edit_get_version(&Host, save_edit)
}

#[napi(js_name = "og_save_edit_types")]
pub fn og_save_edit_types(env: Env, save_edit: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_save_edit_types(&Host, save_edit)
}

#[napi(js_name = "og_save_edit_records")]
pub fn og_save_edit_records(env: Env, save_edit: u32, name: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_save_edit_records(&Host, save_edit, name)
}

#[napi(js_name = "og_save_edit_set_records")]
pub fn og_save_edit_set_records(env: Env, save_edit: u32, name: String, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_save_edit_set_records(&Host, save_edit, name, desc)
}

#[napi(js_name = "og_save_edit_rename_type")]
pub fn og_save_edit_rename_type(env: Env, save_edit: u32, from: String, to: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_save_edit_rename_type(&Host, save_edit, from, to)
}

#[napi(js_name = "og_save_edit_rename_field")]
pub fn og_save_edit_rename_field(env: Env, save_edit: u32, name: String, from: String, to: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_save_edit_rename_field(&Host, save_edit, name, from, to)
}

#[napi(js_name = "og_save_edit_drop_type")]
pub fn og_save_edit_drop_type(env: Env, save_edit: u32, name: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_save_edit_drop_type(&Host, save_edit, name)
}

#[napi(js_name = "og_save_edit_spawn")]
pub fn og_save_edit_spawn(env: Env, save_edit: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_save_edit_spawn(&Host, save_edit, desc)
}

#[napi(js_name = "og_save_edit_text")]
pub fn og_save_edit_text(env: Env, save_edit: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_save_edit_text(&Host, save_edit)
}

#[napi(js_name = "og_save_edit_close")]
pub fn og_save_edit_close(env: Env, save_edit: u32) {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_save_edit_close(&Host, save_edit)
}

#[napi(js_name = "og_spatial_index_get_count")]
pub fn og_spatial_index_get_count(env: Env, spatial_index: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_spatial_index_get_count(&Host, spatial_index)
}

#[napi(js_name = "og_spatial_index_within")]
pub fn og_spatial_index_within(env: Env, spatial_index: u32, center: crate::NodeBytes, radius: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_spatial_index_within(&Host, spatial_index, center, radius)
}

#[napi(js_name = "og_spatial_index_nearest")]
pub fn og_spatial_index_nearest(env: Env, spatial_index: u32, center: crate::NodeBytes, count: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_spatial_index_nearest(&Host, spatial_index, center, count)
}

#[napi(js_name = "og_world_get_tick")]
pub fn og_world_get_tick(env: Env, world: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_get_tick(&Host, world)
}

#[napi(js_name = "og_world_spawn")]
pub fn og_world_spawn(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_spawn(&Host, world, desc)
}

#[napi(js_name = "og_world_despawn")]
pub fn og_world_despawn(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_despawn(&Host, world, entity)
}

#[napi(js_name = "og_world_alive")]
pub fn og_world_alive(env: Env, world: u32, entity: f64) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_alive(&Host, world, entity)
}

#[napi(js_name = "og_world_has")]
pub fn og_world_has(env: Env, world: u32, entity: f64, component: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_has(&Host, world, entity, component)
}

#[napi(js_name = "og_world_insert")]
pub fn og_world_insert(env: Env, world: u32, entity: f64, component: String, value: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_insert(&Host, world, entity, component, value)
}

#[napi(js_name = "og_world_remove")]
pub fn og_world_remove(env: Env, world: u32, entity: f64, component: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_remove(&Host, world, entity, component)
}

#[napi(js_name = "og_world_get")]
pub fn og_world_get(env: Env, world: u32, entity: f64, component: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_get(&Host, world, entity, component)
}

#[napi(js_name = "og_world_set")]
pub fn og_world_set(env: Env, world: u32, entity: f64, component: String, value: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_set(&Host, world, entity, component, value)
}

#[napi(js_name = "og_world_resource")]
pub fn og_world_resource(env: Env, world: u32, resource: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_resource(&Host, world, resource)
}

#[napi(js_name = "og_world_children")]
pub fn og_world_children(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_children(&Host, world, entity)
}

#[napi(js_name = "og_world_removed")]
pub fn og_world_removed(env: Env, world: u32, component: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_removed(&Host, world, component)
}

#[napi(js_name = "og_world_spatial")]
pub fn og_world_spatial(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_spatial(&Host, world, desc)
}

#[napi(js_name = "og_world_state")]
pub fn og_world_state(env: Env, world: u32, name: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_state(&Host, world, name)
}

#[napi(js_name = "og_world_set_state")]
pub fn og_world_set_state(env: Env, world: u32, name: String, value: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_set_state(&Host, world, name, value)
}

#[napi(js_name = "og_world_find")]
pub fn og_world_find(env: Env, world: u32, name: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_find(&Host, world, name)
}

#[napi(js_name = "og_world_prefab_of")]
pub fn og_world_prefab_of(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_prefab_of(&Host, world, entity)
}

#[napi(js_name = "og_world_name_of")]
pub fn og_world_name_of(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_name_of(&Host, world, entity)
}

#[napi(js_name = "og_world_set_name")]
pub fn og_world_set_name(env: Env, world: u32, entity: f64, name: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_set_name(&Host, world, entity, name)
}

#[napi(js_name = "og_world_query")]
pub fn og_world_query(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_query(&Host, world, desc)
}

#[napi(js_name = "og_world_events")]
pub fn og_world_events(env: Env, world: u32, event: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_events(&Host, world, event)
}

#[napi(js_name = "og_world_emit")]
pub fn og_world_emit(env: Env, world: u32, event: String, payload: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_emit(&Host, world, event, payload)
}

#[napi(js_name = "og_world_instantiate")]
pub fn og_world_instantiate(env: Env, world: u32, asset: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_instantiate(&Host, world, asset, desc)
}

#[napi(js_name = "og_world_snapshot")]
pub fn og_world_snapshot(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_snapshot(&Host, world, desc)
}

#[napi(js_name = "og_world_open_save")]
pub fn og_world_open_save(env: Env, world: u32, save: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_open_save(&Host, world, save)
}

#[napi(js_name = "og_world_restore")]
pub fn og_world_restore(env: Env, world: u32, save: String, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_world_restore(&Host, world, save, desc)
}

#[napi(js_name = "og_query_count")]
pub fn og_query_count(env: Env, query: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_query_count(&Host, query)
}

#[napi(js_name = "og_archetype_view_get_count")]
pub fn og_archetype_view_get_count(env: Env, archetype_view: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_archetype_view_get_count(&Host, archetype_view)
}

#[napi(js_name = "og_archetype_view_get_tick")]
pub fn og_archetype_view_get_tick(env: Env, archetype_view: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_archetype_view_get_tick(&Host, archetype_view)
}

#[napi(js_name = "og_archetype_view_get_entities")]
pub fn og_archetype_view_get_entities(env: Env, archetype_view: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_archetype_view_get_entities(&Host, archetype_view)
}

#[napi(js_name = "og_archetype_view_get_rows")]
pub fn og_archetype_view_get_rows(env: Env, archetype_view: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_archetype_view_get_rows(&Host, archetype_view)
}

#[napi(js_name = "og_archetype_view_entity")]
pub fn og_archetype_view_entity(env: Env, archetype_view: u32, index: u32) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as WorldApi>::og_archetype_view_entity(&Host, archetype_view, index)
}

#[napi(js_name = "og_hook_get_name")]
pub fn og_hook_get_name(env: Env, hook: u32) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as SystemApi>::og_hook_get_name(&Host, hook)
}

#[napi(js_name = "og_system_define_hook")]
pub fn og_system_define_hook(env: Env, name: String, component: String, desc: crate::NodeBytes, run: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as SystemApi>::og_system_define_hook(&Host, name, component, desc, run)
}

#[napi(js_name = "og_system_get_name")]
pub fn og_system_get_name(env: Env, system: u32) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as SystemApi>::og_system_get_name(&Host, system)
}

#[napi(js_name = "og_system_get_reads")]
pub fn og_system_get_reads(env: Env, system: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SystemApi>::og_system_get_reads(&Host, system)
}

#[napi(js_name = "og_system_get_writes")]
pub fn og_system_get_writes(env: Env, system: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SystemApi>::og_system_get_writes(&Host, system)
}

#[napi(js_name = "og_system_define_system")]
pub fn og_system_define_system(env: Env, name: String, desc: crate::NodeBytes, run: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as SystemApi>::og_system_define_system(&Host, name, desc, run)
}

#[napi(js_name = "og_game_get_tick")]
pub fn og_game_get_tick(env: Env, game: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as GameApi>::og_game_get_tick(&Host, game)
}

#[napi(js_name = "og_game_get_systems")]
pub fn og_game_get_systems(env: Env, game: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as GameApi>::og_game_get_systems(&Host, game)
}

#[napi(js_name = "og_game_game")]
pub fn og_game_game(env: Env, desc: Option<crate::NodeBytes>) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as GameApi>::og_game_game(&Host, desc)
}

#[napi(js_name = "og_transform_compose")]
pub fn og_transform_compose(env: Env, position: crate::NodeBytes, quaternion: crate::NodeBytes, scale: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_compose(&Host, position, quaternion, scale)
}

#[napi(js_name = "og_transform_decompose")]
pub fn og_transform_decompose(env: Env, matrix: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_decompose(&Host, matrix)
}

#[napi(js_name = "og_transform_matrix_world")]
pub fn og_transform_matrix_world(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_matrix_world(&Host, world, entity)
}

#[napi(js_name = "og_transform_look_at")]
pub fn og_transform_look_at(env: Env, eye: crate::NodeBytes, target: crate::NodeBytes, up: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_look_at(&Host, eye, target, up)
}

#[napi(js_name = "og_transform_face")]
pub fn og_transform_face(env: Env, position: crate::NodeBytes, target: crate::NodeBytes, up: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_face(&Host, position, target, up)
}

#[napi(js_name = "og_transform_forward")]
pub fn og_transform_forward(env: Env, quaternion: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_forward(&Host, quaternion)
}

#[napi(js_name = "og_transform_right")]
pub fn og_transform_right(env: Env, quaternion: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_right(&Host, quaternion)
}

#[napi(js_name = "og_transform_up")]
pub fn og_transform_up(env: Env, quaternion: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_up(&Host, quaternion)
}

#[napi(js_name = "og_transform_camera_forward")]
pub fn og_transform_camera_forward(env: Env, quaternion: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_camera_forward(&Host, quaternion)
}

#[napi(js_name = "og_transform_camera_right")]
pub fn og_transform_camera_right(env: Env, quaternion: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_camera_right(&Host, quaternion)
}

#[napi(js_name = "og_transform_heading")]
pub fn og_transform_heading(env: Env, quaternion: crate::NodeBytes) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_heading(&Host, quaternion)
}

#[napi(js_name = "og_transform_from_heading")]
pub fn og_transform_from_heading(env: Env, heading: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_from_heading(&Host, heading)
}

#[napi(js_name = "og_transform_face2d")]
pub fn og_transform_face2d(env: Env, position: crate::NodeBytes, target: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_face2d(&Host, position, target)
}

#[napi(js_name = "og_transform_forward2d")]
pub fn og_transform_forward2d(env: Env, quaternion: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_forward2d(&Host, quaternion)
}

#[napi(js_name = "og_transform_heading2d")]
pub fn og_transform_heading2d(env: Env, quaternion: crate::NodeBytes) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_heading2d(&Host, quaternion)
}

#[napi(js_name = "og_transform_from_heading2d")]
pub fn og_transform_from_heading2d(env: Env, heading: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_from_heading2d(&Host, heading)
}

#[napi(js_name = "og_transform_from_axis_angle")]
pub fn og_transform_from_axis_angle(env: Env, axis: crate::NodeBytes, angle: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TransformApi>::og_transform_from_axis_angle(&Host, axis, angle)
}

#[napi(js_name = "og_time_set_scale")]
pub fn og_time_set_scale(env: Env, world: u32, scale: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TimeApi>::og_time_set_scale(&Host, world, scale)
}

#[napi(js_name = "og_time_hit_stop")]
pub fn og_time_hit_stop(env: Env, world: u32, ticks: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TimeApi>::og_time_hit_stop(&Host, world, ticks)
}

#[napi(js_name = "og_time_set_group_scale")]
pub fn og_time_set_group_scale(env: Env, world: u32, group: u32, scale: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TimeApi>::og_time_set_group_scale(&Host, world, group, scale)
}

#[napi(js_name = "og_time_group_dt")]
pub fn og_time_group_dt(env: Env, world: u32, entity: f64) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TimeApi>::og_time_group_dt(&Host, world, entity)
}

#[napi(js_name = "og_rng_stream_get_seed")]
pub fn og_rng_stream_get_seed(env: Env, rng_stream: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as RngApi>::og_rng_stream_get_seed(&Host, rng_stream)
}

#[napi(js_name = "og_rng_stream_next")]
pub fn og_rng_stream_next(env: Env, rng_stream: u32) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as RngApi>::og_rng_stream_next(&Host, rng_stream)
}

#[napi(js_name = "og_rng_stream_range")]
pub fn og_rng_stream_range(env: Env, rng_stream: u32, low: f64, high: f64) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as RngApi>::og_rng_stream_range(&Host, rng_stream, low, high)
}

#[napi(js_name = "og_rng_stream_integer")]
pub fn og_rng_stream_integer(env: Env, rng_stream: u32, low: i32, high: i32) -> i32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as RngApi>::og_rng_stream_integer(&Host, rng_stream, low, high)
}

#[napi(js_name = "og_rng_stream_chance")]
pub fn og_rng_stream_chance(env: Env, rng_stream: u32, p: f64) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as RngApi>::og_rng_stream_chance(&Host, rng_stream, p)
}

#[napi(js_name = "og_rng_stream_weighted")]
pub fn og_rng_stream_weighted(env: Env, rng_stream: u32, weights: crate::NodeBytes) -> i32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as RngApi>::og_rng_stream_weighted(&Host, rng_stream, weights)
}

#[napi(js_name = "og_rng_stream_permutation")]
pub fn og_rng_stream_permutation(env: Env, rng_stream: u32, n: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RngApi>::og_rng_stream_permutation(&Host, rng_stream, n)
}

#[napi(js_name = "og_rng_stream_fork")]
pub fn og_rng_stream_fork(env: Env, rng_stream: u32, label: String) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as RngApi>::og_rng_stream_fork(&Host, rng_stream, label)
}

#[napi(js_name = "og_rng_next")]
pub fn og_rng_next(env: Env, world: u32) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as RngApi>::og_rng_next(&Host, world)
}

#[napi(js_name = "og_rng_range")]
pub fn og_rng_range(env: Env, world: u32, low: f64, high: f64) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as RngApi>::og_rng_range(&Host, world, low, high)
}

#[napi(js_name = "og_rng_integer")]
pub fn og_rng_integer(env: Env, world: u32, low: i32, high: i32) -> i32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as RngApi>::og_rng_integer(&Host, world, low, high)
}

#[napi(js_name = "og_rng_chance")]
pub fn og_rng_chance(env: Env, world: u32, p: f64) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as RngApi>::og_rng_chance(&Host, world, p)
}

#[napi(js_name = "og_rng_weighted")]
pub fn og_rng_weighted(env: Env, world: u32, weights: crate::NodeBytes) -> i32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as RngApi>::og_rng_weighted(&Host, world, weights)
}

#[napi(js_name = "og_rng_permutation")]
pub fn og_rng_permutation(env: Env, world: u32, n: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RngApi>::og_rng_permutation(&Host, world, n)
}

#[napi(js_name = "og_rng_fork")]
pub fn og_rng_fork(env: Env, world: u32, label: String) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as RngApi>::og_rng_fork(&Host, world, label)
}

#[napi(js_name = "og_rng_reset")]
pub fn og_rng_reset(env: Env, world: u32) {
    let _env = crate::EnvScope::enter(&env);
    <Host as RngApi>::og_rng_reset(&Host, world)
}

#[napi(js_name = "og_procgen_noise")]
pub fn og_procgen_noise(env: Env, desc: crate::NodeBytes, x: f64, y: f64, z: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_noise(&Host, desc, x, y, z)
}

#[napi(js_name = "og_procgen_noise_grad")]
pub fn og_procgen_noise_grad(env: Env, desc: crate::NodeBytes, x: f64, y: f64, z: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_noise_grad(&Host, desc, x, y, z)
}

#[napi(js_name = "og_procgen_curl_noise")]
pub fn og_procgen_curl_noise(env: Env, desc: crate::NodeBytes, x: f64, y: f64, z: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_curl_noise(&Host, desc, x, y, z)
}

#[napi(js_name = "og_procgen_worley")]
pub fn og_procgen_worley(env: Env, seed: u32, x: f64, y: f64, z: f64, three_d: bool, sites: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_worley(&Host, seed, x, y, z, three_d, sites)
}

#[napi(js_name = "og_procgen_noise_grid")]
pub fn og_procgen_noise_grid(env: Env, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_noise_grid(&Host, desc)
}

#[napi(js_name = "og_procgen_poisson_disk")]
pub fn og_procgen_poisson_disk(env: Env, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_poisson_disk(&Host, desc)
}

#[napi(js_name = "og_procgen_place")]
pub fn og_procgen_place(env: Env, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_place(&Host, desc)
}

#[napi(js_name = "og_procgen_bsp")]
pub fn og_procgen_bsp(env: Env, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_bsp(&Host, desc)
}

#[napi(js_name = "og_procgen_wfc")]
pub fn og_procgen_wfc(env: Env, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_wfc(&Host, desc)
}

#[napi(js_name = "og_procgen_caves")]
pub fn og_procgen_caves(env: Env, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_caves(&Host, desc)
}

#[napi(js_name = "og_procgen_room_graph")]
pub fn og_procgen_room_graph(env: Env, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_room_graph(&Host, desc)
}

#[napi(js_name = "og_procgen_wfc_overlap")]
pub fn og_procgen_wfc_overlap(env: Env, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_wfc_overlap(&Host, desc)
}

#[napi(js_name = "og_procgen_heightmap")]
pub fn og_procgen_heightmap(env: Env, desc: Option<crate::NodeBytes>, heights: Option<crate::NodeBytes>, preserve: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_heightmap(&Host, desc, heights, preserve)
}

#[napi(js_name = "og_procgen_terrain_tile")]
pub fn og_procgen_terrain_tile(env: Env, desc: crate::NodeBytes, x: u32, z: u32, heights: Option<crate::NodeBytes>, preserve: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_terrain_tile(&Host, desc, x, z, heights, preserve)
}

#[napi(js_name = "og_procgen_terrain_volume")]
pub fn og_procgen_terrain_volume(env: Env, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_terrain_volume(&Host, desc)
}

#[napi(js_name = "og_procgen_spline_conform")]
pub fn og_procgen_spline_conform(env: Env, desc: Option<crate::NodeBytes>, section: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_spline_conform(&Host, desc, section)
}

#[napi(js_name = "og_procgen_spline_along")]
pub fn og_procgen_spline_along(env: Env, desc: Option<crate::NodeBytes>, along: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_spline_along(&Host, desc, along)
}

#[napi(js_name = "og_procgen_spline_ribbon")]
pub fn og_procgen_spline_ribbon(env: Env, desc: Option<crate::NodeBytes>, ribbon: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_spline_ribbon(&Host, desc, ribbon)
}

#[napi(js_name = "og_procgen_building")]
pub fn og_procgen_building(env: Env, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_building(&Host, desc)
}

#[napi(js_name = "og_procgen_modular")]
pub fn og_procgen_modular(env: Env, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_modular(&Host, desc)
}

#[napi(js_name = "og_procgen_plant")]
pub fn og_procgen_plant(env: Env, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_plant(&Host, desc)
}

#[napi(js_name = "og_procgen_fracture")]
pub fn og_procgen_fracture(env: Env, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProcgenApi>::og_procgen_fracture(&Host, desc)
}

#[napi(js_name = "og_input_intent")]
pub fn og_input_intent(env: Env, world: u32, event: String, payload: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_intent(&Host, world, event, payload)
}

#[napi(js_name = "og_input_take_intents")]
pub fn og_input_take_intents(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_take_intents(&Host, world)
}

#[napi(js_name = "og_input_replay_intent")]
pub fn og_input_replay_intent(env: Env, world: u32, intent: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_replay_intent(&Host, world, intent)
}

#[napi(js_name = "og_input_define_action")]
pub fn og_input_define_action(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_define_action(&Host, world, desc)
}

#[napi(js_name = "og_input_actions")]
pub fn og_input_actions(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_actions(&Host, world)
}

#[napi(js_name = "og_input_action")]
pub fn og_input_action(env: Env, world: u32, name: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_action(&Host, world, name)
}

#[napi(js_name = "og_input_consume")]
pub fn og_input_consume(env: Env, world: u32, name: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_consume(&Host, world, name)
}

#[napi(js_name = "og_input_is_action_down")]
pub fn og_input_is_action_down(env: Env, world: u32, name: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_is_action_down(&Host, world, name)
}

#[napi(js_name = "og_input_is_action_just_pressed")]
pub fn og_input_is_action_just_pressed(env: Env, world: u32, name: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_is_action_just_pressed(&Host, world, name)
}

#[napi(js_name = "og_input_is_action_just_released")]
pub fn og_input_is_action_just_released(env: Env, world: u32, name: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_is_action_just_released(&Host, world, name)
}

#[napi(js_name = "og_input_is_action_long_pressed")]
pub fn og_input_is_action_long_pressed(env: Env, world: u32, name: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_is_action_long_pressed(&Host, world, name)
}

#[napi(js_name = "og_input_action_value")]
pub fn og_input_action_value(env: Env, world: u32, name: String) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_action_value(&Host, world, name)
}

#[napi(js_name = "og_input_action_vector")]
pub fn og_input_action_vector(env: Env, world: u32, name: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_action_vector(&Host, world, name)
}

#[napi(js_name = "og_input_move_relative")]
pub fn og_input_move_relative(env: Env, world: u32, name: String, camera: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_move_relative(&Host, world, name, camera)
}

#[napi(js_name = "og_input_set_action_maps")]
pub fn og_input_set_action_maps(env: Env, world: u32, action_maps: crate::NodeBytes) {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_set_action_maps(&Host, world, action_maps)
}

#[napi(js_name = "og_input_action_maps")]
pub fn og_input_action_maps(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_action_maps(&Host, world)
}

#[napi(js_name = "og_input_rebind")]
pub fn og_input_rebind(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_rebind(&Host, world, desc)
}

#[napi(js_name = "og_input_conflicts")]
pub fn og_input_conflicts(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_conflicts(&Host, world, desc)
}

#[napi(js_name = "og_input_reset_bindings")]
pub fn og_input_reset_bindings(env: Env, world: u32, action: Option<String>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_reset_bindings(&Host, world, action)
}

#[napi(js_name = "og_input_set_toggle")]
pub fn og_input_set_toggle(env: Env, world: u32, action: String, on: bool) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_set_toggle(&Host, world, action, on)
}

#[napi(js_name = "og_input_save_bindings")]
pub fn og_input_save_bindings(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_save_bindings(&Host, world)
}

#[napi(js_name = "og_input_load_bindings")]
pub fn og_input_load_bindings(env: Env, world: u32, bindings: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_load_bindings(&Host, world, bindings)
}

#[napi(js_name = "og_input_start_capture")]
pub fn og_input_start_capture(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_start_capture(&Host, world, desc)
}

#[napi(js_name = "og_input_capture")]
pub fn og_input_capture(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_capture(&Host, world)
}

#[napi(js_name = "og_input_cancel_capture")]
pub fn og_input_cancel_capture(env: Env, world: u32) {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_cancel_capture(&Host, world)
}

#[napi(js_name = "og_input_apply_capture")]
pub fn og_input_apply_capture(env: Env, world: u32, policy: Option<String>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_apply_capture(&Host, world, policy)
}

#[napi(js_name = "og_input_glyph")]
pub fn og_input_glyph(env: Env, world: u32, action: String, device: Option<String>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_glyph(&Host, world, action, device)
}

#[napi(js_name = "og_input_glyphs")]
pub fn og_input_glyphs(env: Env, world: u32, action: String, device: Option<String>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_glyphs(&Host, world, action, device)
}

#[napi(js_name = "og_input_control_glyph")]
pub fn og_input_control_glyph(env: Env, control: String, device: Option<String>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_control_glyph(&Host, control, device)
}

#[napi(js_name = "og_input_device")]
pub fn og_input_device(env: Env, world: u32) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_device(&Host, world)
}

#[napi(js_name = "og_input_pad_device")]
pub fn og_input_pad_device(env: Env, world: u32, pad: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_pad_device(&Host, world, pad)
}

#[napi(js_name = "og_input_set_deadzones")]
pub fn og_input_set_deadzones(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_set_deadzones(&Host, world, desc)
}

#[napi(js_name = "og_input_set_sensitivity")]
pub fn og_input_set_sensitivity(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_set_sensitivity(&Host, world, desc)
}

#[napi(js_name = "og_input_sensitivity")]
pub fn og_input_sensitivity(env: Env, world: u32, action: String, device: Option<String>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_sensitivity(&Host, world, action, device)
}

#[napi(js_name = "og_input_set_keyboard_layout")]
pub fn og_input_set_keyboard_layout(env: Env, labels: crate::NodeBytes) {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_set_keyboard_layout(&Host, labels)
}

#[napi(js_name = "og_input_keyboard_layout")]
pub fn og_input_keyboard_layout(env: Env) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_keyboard_layout(&Host)
}

#[napi(js_name = "og_input_set_mouse")]
pub fn og_input_set_mouse(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_set_mouse(&Host, world, desc)
}

#[napi(js_name = "og_input_mouse")]
pub fn og_input_mouse(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_mouse(&Host, world)
}

#[napi(js_name = "og_input_rumble")]
pub fn og_input_rumble(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_rumble(&Host, world, desc)
}

#[napi(js_name = "og_input_down")]
pub fn og_input_down(env: Env, world: u32, key: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_down(&Host, world, key)
}

#[napi(js_name = "og_input_just_pressed")]
pub fn og_input_just_pressed(env: Env, world: u32, key: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_just_pressed(&Host, world, key)
}

#[napi(js_name = "og_input_just_released")]
pub fn og_input_just_released(env: Env, world: u32, key: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_just_released(&Host, world, key)
}

#[napi(js_name = "og_input_axis")]
pub fn og_input_axis(env: Env, world: u32, negative: String, positive: String) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_axis(&Host, world, negative, positive)
}

#[napi(js_name = "og_input_axis2")]
pub fn og_input_axis2(env: Env, world: u32, left: String, right: String, down: String, up: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_axis2(&Host, world, left, right, down, up)
}

#[napi(js_name = "og_input_button_down")]
pub fn og_input_button_down(env: Env, world: u32, button: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_button_down(&Host, world, button)
}

#[napi(js_name = "og_input_button_just_pressed")]
pub fn og_input_button_just_pressed(env: Env, world: u32, button: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_button_just_pressed(&Host, world, button)
}

#[napi(js_name = "og_input_button_just_released")]
pub fn og_input_button_just_released(env: Env, world: u32, button: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_input_button_just_released(&Host, world, button)
}

#[napi(js_name = "og_pointers_down")]
pub fn og_pointers_down(env: Env, world: u32, id: u32) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_pointers_down(&Host, world, id)
}

#[napi(js_name = "og_pointers_just_pressed")]
pub fn og_pointers_just_pressed(env: Env, world: u32, id: u32) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_pointers_just_pressed(&Host, world, id)
}

#[napi(js_name = "og_pointers_just_released")]
pub fn og_pointers_just_released(env: Env, world: u32, id: u32) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_pointers_just_released(&Host, world, id)
}

#[napi(js_name = "og_pointers_position")]
pub fn og_pointers_position(env: Env, world: u32, id: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_pointers_position(&Host, world, id)
}

#[napi(js_name = "og_pointers_start")]
pub fn og_pointers_start(env: Env, world: u32, id: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_pointers_start(&Host, world, id)
}

#[napi(js_name = "og_pointers_count")]
pub fn og_pointers_count(env: Env, world: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_pointers_count(&Host, world)
}

#[napi(js_name = "og_gamepad_connected")]
pub fn og_gamepad_connected(env: Env, world: u32, pad: Option<u32>) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_gamepad_connected(&Host, world, pad)
}

#[napi(js_name = "og_gamepad_down")]
pub fn og_gamepad_down(env: Env, world: u32, button: String, pad: Option<u32>) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_gamepad_down(&Host, world, button, pad)
}

#[napi(js_name = "og_gamepad_just_pressed")]
pub fn og_gamepad_just_pressed(env: Env, world: u32, button: String, pad: Option<u32>) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_gamepad_just_pressed(&Host, world, button, pad)
}

#[napi(js_name = "og_gamepad_just_released")]
pub fn og_gamepad_just_released(env: Env, world: u32, button: String, pad: Option<u32>) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_gamepad_just_released(&Host, world, button, pad)
}

#[napi(js_name = "og_gamepad_axis")]
pub fn og_gamepad_axis(env: Env, world: u32, axis: String, pad: Option<u32>) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as InputApi>::og_gamepad_axis(&Host, world, axis, pad)
}

#[napi(js_name = "og_camera_look_at")]
pub fn og_camera_look_at(env: Env, world: u32, target: crate::NodeBytes) {
    let _env = crate::EnvScope::enter(&env);
    <Host as CameraApi>::og_camera_look_at(&Host, world, target)
}

#[napi(js_name = "og_camera_world_to_screen")]
pub fn og_camera_world_to_screen(env: Env, world: u32, point: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as CameraApi>::og_camera_world_to_screen(&Host, world, point)
}

#[napi(js_name = "og_camera_screen_to_ray")]
pub fn og_camera_screen_to_ray(env: Env, world: u32, x: f64, y: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as CameraApi>::og_camera_screen_to_ray(&Host, world, x, y)
}

#[napi(js_name = "og_camera_shake")]
pub fn og_camera_shake(env: Env, world: u32, trauma: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as CameraApi>::og_camera_shake(&Host, world, trauma)
}

#[napi(js_name = "og_camera_punch")]
pub fn og_camera_punch(env: Env, world: u32, amount: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as CameraApi>::og_camera_punch(&Host, world, amount)
}

#[napi(js_name = "og_camera_kick")]
pub fn og_camera_kick(env: Env, world: u32, direction: crate::NodeBytes, distance: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as CameraApi>::og_camera_kick(&Host, world, direction, distance)
}

#[napi(js_name = "og_render_snap")]
pub fn og_render_snap(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_snap(&Host, world, entity)
}

#[napi(js_name = "og_render_snap_camera")]
pub fn og_render_snap_camera(env: Env, world: u32) {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_snap_camera(&Host, world)
}

#[napi(js_name = "og_render_compile")]
pub fn og_render_compile(env: Env, world: u32) {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_compile(&Host, world)
}

#[napi(js_name = "og_render_reveal")]
pub fn og_render_reveal(env: Env, world: u32, entity: f64, seconds: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_reveal(&Host, world, entity, seconds)
}

#[napi(js_name = "og_render_ribbon")]
pub fn og_render_ribbon(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_ribbon(&Host, world, desc)
}

#[napi(js_name = "og_render_sprite")]
pub fn og_render_sprite(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_sprite(&Host, world, desc)
}

#[napi(js_name = "og_render_floating_text")]
pub fn og_render_floating_text(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_floating_text(&Host, world, desc)
}

#[napi(js_name = "og_render_measure_text")]
pub fn og_render_measure_text(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_measure_text(&Host, world, desc)
}

#[napi(js_name = "og_render_box_geometry")]
pub fn og_render_box_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_box_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_plane_geometry")]
pub fn og_render_plane_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_plane_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_sphere_geometry")]
pub fn og_render_sphere_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_sphere_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_standard_material")]
pub fn og_render_standard_material(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_standard_material(&Host, world, desc)
}

#[napi(js_name = "og_render_update_material")]
pub fn og_render_update_material(env: Env, world: u32, material: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_update_material(&Host, world, material, desc)
}

#[napi(js_name = "og_render_shader_material")]
pub fn og_render_shader_material(env: Env, world: u32, shader: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_shader_material(&Host, world, shader, desc)
}

#[napi(js_name = "og_render_set_material_shader")]
pub fn og_render_set_material_shader(env: Env, world: u32, material: f64, shader: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_set_material_shader(&Host, world, material, shader)
}

#[napi(js_name = "og_render_set_shader_param")]
pub fn og_render_set_shader_param(env: Env, world: u32, material: f64, name: String, value: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_set_shader_param(&Host, world, material, name, value)
}

#[napi(js_name = "og_render_apply_look")]
pub fn og_render_apply_look(env: Env, world: u32, look: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_apply_look(&Host, world, look)
}

#[napi(js_name = "og_render_apply_quality")]
pub fn og_render_apply_quality(env: Env, world: u32, preset: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_apply_quality(&Host, world, preset)
}

#[napi(js_name = "og_render_set_display")]
pub fn og_render_set_display(env: Env, world: u32, settings: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_set_display(&Host, world, settings)
}

#[napi(js_name = "og_render_reset_display")]
pub fn og_render_reset_display(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_reset_display(&Host, world)
}

#[napi(js_name = "og_render_display")]
pub fn og_render_display(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_display(&Host, world)
}

#[napi(js_name = "og_render_look")]
pub fn og_render_look(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_look(&Host, world)
}

#[napi(js_name = "og_render_capabilities")]
pub fn og_render_capabilities(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_capabilities(&Host, world)
}

#[napi(js_name = "og_render_text")]
pub fn og_render_text(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_text(&Host, world, desc)
}

#[napi(js_name = "og_render_buffer_geometry")]
pub fn og_render_buffer_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_buffer_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_update_geometry")]
pub fn og_render_update_geometry(env: Env, world: u32, geometry: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_update_geometry(&Host, world, geometry, desc)
}

#[napi(js_name = "og_render_geometry_info")]
pub fn og_render_geometry_info(env: Env, world: u32, geometry: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_geometry_info(&Host, world, geometry)
}

#[napi(js_name = "og_render_cylinder_geometry")]
pub fn og_render_cylinder_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_cylinder_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_cone_geometry")]
pub fn og_render_cone_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_cone_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_capsule_geometry")]
pub fn og_render_capsule_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_capsule_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_torus_geometry")]
pub fn og_render_torus_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_torus_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_ring_geometry")]
pub fn og_render_ring_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_ring_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_circle_geometry")]
pub fn og_render_circle_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_circle_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_tube_geometry")]
pub fn og_render_tube_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_tube_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_shape_geometry")]
pub fn og_render_shape_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_shape_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_extrude_geometry")]
pub fn og_render_extrude_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_extrude_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_lathe_geometry")]
pub fn og_render_lathe_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_lathe_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_polyhedron_geometry")]
pub fn og_render_polyhedron_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_polyhedron_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_icosahedron_geometry")]
pub fn og_render_icosahedron_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_icosahedron_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_dodecahedron_geometry")]
pub fn og_render_dodecahedron_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_dodecahedron_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_octahedron_geometry")]
pub fn og_render_octahedron_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_octahedron_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_tetrahedron_geometry")]
pub fn og_render_tetrahedron_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_tetrahedron_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_rock_geometry")]
pub fn og_render_rock_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_rock_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_sweep_geometry")]
pub fn og_render_sweep_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_sweep_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_csg_geometry")]
pub fn og_render_csg_geometry(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_csg_geometry(&Host, world, desc)
}

#[napi(js_name = "og_render_merge_geometries")]
pub fn og_render_merge_geometries(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_merge_geometries(&Host, world, desc)
}

#[napi(js_name = "og_render_lines")]
pub fn og_render_lines(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_lines(&Host, world, desc)
}

#[napi(js_name = "og_render_points")]
pub fn og_render_points(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_points(&Host, world, desc)
}

#[napi(js_name = "og_render_raycast")]
pub fn og_render_raycast(env: Env, world: u32, ray: crate::NodeBytes, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_raycast(&Host, world, ray, desc)
}

#[napi(js_name = "og_render_light2d_at")]
pub fn og_render_light2d_at(env: Env, world: u32, point: crate::NodeBytes, layers: Option<u32>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_light2d_at(&Host, world, point, layers)
}

#[napi(js_name = "og_render_render_target")]
pub fn og_render_render_target(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_render_target(&Host, world, desc)
}

#[napi(js_name = "og_render_set_post_param")]
pub fn og_render_set_post_param(env: Env, world: u32, post: f64, name: String, value: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_set_post_param(&Host, world, post, name, value)
}

#[napi(js_name = "og_render_post_errors")]
pub fn og_render_post_errors(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_post_errors(&Host, world)
}

#[napi(js_name = "og_render_baked_lighting")]
pub fn og_render_baked_lighting(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as RenderApi>::og_render_baked_lighting(&Host, world)
}

#[napi(js_name = "og_load_field")]
pub fn og_load_field(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_field(&Host, world, path)
}

#[napi(js_name = "og_load_bundle")]
pub fn og_load_bundle(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_bundle(&Host, world, path)
}

#[napi(js_name = "og_load_bundle_info")]
pub fn og_load_bundle_info(env: Env, world: u32, asset: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_bundle_info(&Host, world, asset)
}

#[napi(js_name = "og_load_progress")]
pub fn og_load_progress(env: Env, world: u32, asset: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_progress(&Host, world, asset)
}

#[napi(js_name = "og_load_default_bundle")]
pub fn og_load_default_bundle(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_default_bundle(&Host, world)
}

#[napi(js_name = "og_load_gltf")]
pub fn og_load_gltf(env: Env, world: u32, path: String, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_gltf(&Host, world, path, desc)
}

#[napi(js_name = "og_load_scene")]
pub fn og_load_scene(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_scene(&Host, world, path)
}

#[napi(js_name = "og_load_prefab")]
pub fn og_load_prefab(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_prefab(&Host, world, path)
}

#[napi(js_name = "og_load_font")]
pub fn og_load_font(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_font(&Host, world, path)
}

#[napi(js_name = "og_load_font_info")]
pub fn og_load_font_info(env: Env, world: u32, font: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_font_info(&Host, world, font)
}

#[napi(js_name = "og_load_sound")]
pub fn og_load_sound(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_sound(&Host, world, path)
}

#[napi(js_name = "og_load_lut")]
pub fn og_load_lut(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_lut(&Host, world, path)
}

#[napi(js_name = "og_load_environment")]
pub fn og_load_environment(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_environment(&Host, world, path)
}

#[napi(js_name = "og_load_environment_sun")]
pub fn og_load_environment_sun(env: Env, world: u32, map: f64, rotation: Option<f64>, intensity: Option<f64>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_environment_sun(&Host, world, map, rotation, intensity)
}

#[napi(js_name = "og_load_emitter")]
pub fn og_load_emitter(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_emitter(&Host, world, path)
}

#[napi(js_name = "og_load_effect")]
pub fn og_load_effect(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_effect(&Host, world, path)
}

#[napi(js_name = "og_load_shader")]
pub fn og_load_shader(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_shader(&Host, world, path)
}

#[napi(js_name = "og_load_post")]
pub fn og_load_post(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_post(&Host, world, path)
}

#[napi(js_name = "og_load_vector")]
pub fn og_load_vector(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_vector(&Host, world, path)
}

#[napi(js_name = "og_load_ui_material")]
pub fn og_load_ui_material(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_ui_material(&Host, world, path)
}

#[napi(js_name = "og_load_texture")]
pub fn og_load_texture(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_texture(&Host, world, path)
}

#[napi(js_name = "og_load_texture_array")]
pub fn og_load_texture_array(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_texture_array(&Host, world, path)
}

#[napi(js_name = "og_load_style")]
pub fn og_load_style(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_style(&Host, world, path)
}

#[napi(js_name = "og_load_layout")]
pub fn og_load_layout(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_layout(&Host, world, path)
}

#[napi(js_name = "og_load_look")]
pub fn og_load_look(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_look(&Host, world, path)
}

#[napi(js_name = "og_load_look_info")]
pub fn og_load_look_info(env: Env, world: u32, look: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_look_info(&Host, world, look)
}

#[napi(js_name = "og_load_palette")]
pub fn og_load_palette(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_palette(&Host, world, path)
}

#[napi(js_name = "og_load_sound_info")]
pub fn og_load_sound_info(env: Env, world: u32, sound: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_sound_info(&Host, world, sound)
}

#[napi(js_name = "og_load_status")]
pub fn og_load_status(env: Env, world: u32, asset: f64) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_status(&Host, world, asset)
}

#[napi(js_name = "og_load_error")]
pub fn og_load_error(env: Env, world: u32, asset: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_error(&Host, world, asset)
}

#[napi(js_name = "og_load_gltf_info")]
pub fn og_load_gltf_info(env: Env, world: u32, asset: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_gltf_info(&Host, world, asset)
}

#[napi(js_name = "og_load_animation")]
pub fn og_load_animation(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_animation(&Host, world, path)
}

#[napi(js_name = "og_load_animgraph")]
pub fn og_load_animgraph(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_animgraph(&Host, world, path)
}

#[napi(js_name = "og_load_rig")]
pub fn og_load_rig(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_rig(&Host, world, path)
}

#[napi(js_name = "og_load_flipbook")]
pub fn og_load_flipbook(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_flipbook(&Host, world, path)
}

#[napi(js_name = "og_load_tilemap")]
pub fn og_load_tilemap(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_tilemap(&Host, world, path)
}

#[napi(js_name = "og_load_video")]
pub fn og_load_video(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_video(&Host, world, path)
}

#[napi(js_name = "og_load_video_info")]
pub fn og_load_video_info(env: Env, world: u32, video: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_video_info(&Host, world, video)
}

#[napi(js_name = "og_load_timeline")]
pub fn og_load_timeline(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_timeline(&Host, world, path)
}

#[napi(js_name = "og_load_vfx")]
pub fn og_load_vfx(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_vfx(&Host, world, path)
}

#[napi(js_name = "og_load_rig2d")]
pub fn og_load_rig2d(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_rig2d(&Host, world, path)
}

#[napi(js_name = "og_load_image_data")]
pub fn og_load_image_data(env: Env, world: u32, name: String, bytes: crate::NodeBytes, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_image_data(&Host, world, name, bytes, desc)
}

#[napi(js_name = "og_load_gltf_data")]
pub fn og_load_gltf_data(env: Env, world: u32, name: String, bytes: crate::NodeBytes, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_gltf_data(&Host, world, name, bytes, desc)
}

#[napi(js_name = "og_load_environment_data")]
pub fn og_load_environment_data(env: Env, world: u32, name: String, bytes: crate::NodeBytes, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_environment_data(&Host, world, name, bytes, desc)
}

#[napi(js_name = "og_load_data")]
pub fn og_load_data(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_data(&Host, world, desc)
}

#[napi(js_name = "og_load_data_json")]
pub fn og_load_data_json(env: Env, world: u32, asset: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_data_json(&Host, world, asset)
}

#[napi(js_name = "og_load_data_bytes")]
pub fn og_load_data_bytes(env: Env, world: u32, asset: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_data_bytes(&Host, world, asset)
}

#[napi(js_name = "og_load_pack")]
pub fn og_load_pack(env: Env, world: u32, entry: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_pack(&Host, world, entry)
}

#[napi(js_name = "og_load_environment_info")]
pub fn og_load_environment_info(env: Env, world: u32, asset: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_environment_info(&Host, world, asset)
}

#[napi(js_name = "og_load_release")]
pub fn og_load_release(env: Env, world: u32, asset: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_release(&Host, world, asset)
}

#[napi(js_name = "og_load_image_info")]
pub fn og_load_image_info(env: Env, world: u32, asset: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_image_info(&Host, world, asset)
}

#[napi(js_name = "og_load_completions")]
pub fn og_load_completions(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_completions(&Host, world)
}

#[napi(js_name = "og_load_replay_completions")]
pub fn og_load_replay_completions(env: Env, world: u32, completions: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadApi>::og_load_replay_completions(&Host, world, completions)
}

#[napi(js_name = "og_physics_resize_character")]
pub fn og_physics_resize_character(env: Env, world: u32, entity: f64, height: f64, radius: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_resize_character(&Host, world, entity, height, radius)
}

#[napi(js_name = "og_physics_water")]
pub fn og_physics_water(env: Env, world: u32, point: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_water(&Host, world, point)
}

#[napi(js_name = "og_physics_water_height")]
pub fn og_physics_water_height(env: Env, world: u32, entity: f64, x: f64, z: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_water_height(&Host, world, entity, x, z)
}

#[napi(js_name = "og_physics_cast_ray")]
pub fn og_physics_cast_ray(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_cast_ray(&Host, world, desc)
}

#[napi(js_name = "og_physics_cast_ray_all")]
pub fn og_physics_cast_ray_all(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_cast_ray_all(&Host, world, desc)
}

#[napi(js_name = "og_physics_project_point")]
pub fn og_physics_project_point(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_project_point(&Host, world, desc)
}

#[napi(js_name = "og_physics_cast_shape")]
pub fn og_physics_cast_shape(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_cast_shape(&Host, world, desc)
}

#[napi(js_name = "og_physics_cast_shape_all")]
pub fn og_physics_cast_shape_all(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_cast_shape_all(&Host, world, desc)
}

#[napi(js_name = "og_physics_overlap")]
pub fn og_physics_overlap(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_overlap(&Host, world, desc)
}

#[napi(js_name = "og_physics_overlap_point")]
pub fn og_physics_overlap_point(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_overlap_point(&Host, world, desc)
}

#[napi(js_name = "og_physics_mass_properties")]
pub fn og_physics_mass_properties(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_mass_properties(&Host, world, entity)
}

#[napi(js_name = "og_physics_velocity_at_point")]
pub fn og_physics_velocity_at_point(env: Env, world: u32, entity: f64, point: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_velocity_at_point(&Host, world, entity, point)
}

#[napi(js_name = "og_physics_sensor_contents")]
pub fn og_physics_sensor_contents(env: Env, world: u32, sensor: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_sensor_contents(&Host, world, sensor)
}

#[napi(js_name = "og_physics_apply_force")]
pub fn og_physics_apply_force(env: Env, world: u32, entity: f64, force: crate::NodeBytes, point: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_apply_force(&Host, world, entity, force, point)
}

#[napi(js_name = "og_physics_apply_impulse")]
pub fn og_physics_apply_impulse(env: Env, world: u32, entity: f64, impulse: crate::NodeBytes, point: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_apply_impulse(&Host, world, entity, impulse, point)
}

#[napi(js_name = "og_physics_apply_torque")]
pub fn og_physics_apply_torque(env: Env, world: u32, entity: f64, torque: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_apply_torque(&Host, world, entity, torque)
}

#[napi(js_name = "og_physics_apply_torque_impulse")]
pub fn og_physics_apply_torque_impulse(env: Env, world: u32, entity: f64, torque: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_apply_torque_impulse(&Host, world, entity, torque)
}

#[napi(js_name = "og_physics_set_mesh")]
pub fn og_physics_set_mesh(env: Env, world: u32, mesh: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_set_mesh(&Host, world, mesh, desc)
}

#[napi(js_name = "og_physics_rope_points")]
pub fn og_physics_rope_points(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_rope_points(&Host, world, entity)
}

#[napi(js_name = "og_physics_garment_points")]
pub fn og_physics_garment_points(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_garment_points(&Host, world, entity)
}

#[napi(js_name = "og_physics_cloth_points")]
pub fn og_physics_cloth_points(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_cloth_points(&Host, world, entity)
}

#[napi(js_name = "og_physics_soft_body_points")]
pub fn og_physics_soft_body_points(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_soft_body_points(&Host, world, entity)
}

#[napi(js_name = "og_physics_fluid_particles")]
pub fn og_physics_fluid_particles(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_fluid_particles(&Host, world, entity)
}

#[napi(js_name = "og_physics_fluid3d_particles")]
pub fn og_physics_fluid3d_particles(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_fluid3d_particles(&Host, world, entity)
}

#[napi(js_name = "og_physics_vehicle_wheels")]
pub fn og_physics_vehicle_wheels(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_vehicle_wheels(&Host, world, entity)
}

#[napi(js_name = "og_physics_ragdoll_rig_from_skeleton")]
pub fn og_physics_ragdoll_rig_from_skeleton(env: Env, world: u32, skeleton: f64, bones: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_ragdoll_rig_from_skeleton(&Host, world, skeleton, bones)
}

#[napi(js_name = "og_physics_set_ragdoll_rig")]
pub fn og_physics_set_ragdoll_rig(env: Env, world: u32, entity: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_set_ragdoll_rig(&Host, world, entity, desc)
}

#[napi(js_name = "og_physics_ragdoll_pose")]
pub fn og_physics_ragdoll_pose(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_ragdoll_pose(&Host, world, entity)
}

#[napi(js_name = "og_physics_apply_ragdoll_impulse")]
pub fn og_physics_apply_ragdoll_impulse(env: Env, world: u32, entity: f64, bone_index: u32, impulse: crate::NodeBytes, point: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_apply_ragdoll_impulse(&Host, world, entity, bone_index, impulse, point)
}

#[napi(js_name = "og_physics_stats")]
pub fn og_physics_stats(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PhysicsApi>::og_physics_stats(&Host, world)
}

#[napi(js_name = "og_atmosphere_time_of_day")]
pub fn og_atmosphere_time_of_day(env: Env, world: u32) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as AtmosphereApi>::og_atmosphere_time_of_day(&Host, world)
}

#[napi(js_name = "og_atmosphere_season")]
pub fn og_atmosphere_season(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AtmosphereApi>::og_atmosphere_season(&Host, world)
}

#[napi(js_name = "og_anim_get_node_matrix")]
pub fn og_anim_get_node_matrix(env: Env, world: u32, entity: f64, node: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AnimApi>::og_anim_get_node_matrix(&Host, world, entity, node)
}

#[napi(js_name = "og_anim_graph")]
pub fn og_anim_graph(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AnimApi>::og_anim_graph(&Host, world, desc)
}

#[napi(js_name = "og_anim_humanoid")]
pub fn og_anim_humanoid(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AnimApi>::og_anim_humanoid(&Host, world, desc)
}

#[napi(js_name = "og_anim_retarget")]
pub fn og_anim_retarget(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AnimApi>::og_anim_retarget(&Host, world, desc)
}

#[napi(js_name = "og_anim_mirror")]
pub fn og_anim_mirror(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AnimApi>::og_anim_mirror(&Host, world, desc)
}

#[napi(js_name = "og_anim_rig2d_info")]
pub fn og_anim_rig2d_info(env: Env, world: u32, rig: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AnimApi>::og_anim_rig2d_info(&Host, world, rig)
}

#[napi(js_name = "og_anim_skeleton2d_boxes")]
pub fn og_anim_skeleton2d_boxes(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AnimApi>::og_anim_skeleton2d_boxes(&Host, world, entity)
}

#[napi(js_name = "og_tween_timeline_get_tween")]
pub fn og_tween_timeline_get_tween(env: Env, tween_timeline: u32) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_get_tween(&Host, tween_timeline)
}

#[napi(js_name = "og_tween_timeline_get_error")]
pub fn og_tween_timeline_get_error(env: Env, tween_timeline: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_get_error(&Host, tween_timeline)
}

#[napi(js_name = "og_tween_timeline_to")]
pub fn og_tween_timeline_to(env: Env, tween_timeline: u32, targets: crate::NodeBytes, vars: Option<crate::NodeBytes>, position: Option<crate::NodeBytes>) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_to(&Host, tween_timeline, targets, vars, position)
}

#[napi(js_name = "og_tween_timeline_from")]
pub fn og_tween_timeline_from(env: Env, tween_timeline: u32, targets: crate::NodeBytes, vars: Option<crate::NodeBytes>, position: Option<crate::NodeBytes>) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_from(&Host, tween_timeline, targets, vars, position)
}

#[napi(js_name = "og_tween_timeline_from_to")]
pub fn og_tween_timeline_from_to(env: Env, tween_timeline: u32, targets: crate::NodeBytes, vars: Option<crate::NodeBytes>, position: Option<crate::NodeBytes>) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_from_to(&Host, tween_timeline, targets, vars, position)
}

#[napi(js_name = "og_tween_timeline_set")]
pub fn og_tween_timeline_set(env: Env, tween_timeline: u32, targets: crate::NodeBytes, vars: Option<crate::NodeBytes>, position: Option<crate::NodeBytes>) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_set(&Host, tween_timeline, targets, vars, position)
}

#[napi(js_name = "og_tween_timeline_call")]
pub fn og_tween_timeline_call(env: Env, tween_timeline: u32, name: String, position: Option<crate::NodeBytes>) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_call(&Host, tween_timeline, name, position)
}

#[napi(js_name = "og_tween_timeline_add_label")]
pub fn og_tween_timeline_add_label(env: Env, tween_timeline: u32, label: String, position: Option<crate::NodeBytes>) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_add_label(&Host, tween_timeline, label, position)
}

#[napi(js_name = "og_tween_timeline_add")]
pub fn og_tween_timeline_add(env: Env, tween_timeline: u32, child: crate::NodeBytes, position: Option<crate::NodeBytes>) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_add(&Host, tween_timeline, child, position)
}

#[napi(js_name = "og_tween_timeline_play")]
pub fn og_tween_timeline_play(env: Env, tween_timeline: u32, from: Option<crate::NodeBytes>) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_play(&Host, tween_timeline, from)
}

#[napi(js_name = "og_tween_timeline_pause")]
pub fn og_tween_timeline_pause(env: Env, tween_timeline: u32, at: Option<crate::NodeBytes>) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_pause(&Host, tween_timeline, at)
}

#[napi(js_name = "og_tween_timeline_resume")]
pub fn og_tween_timeline_resume(env: Env, tween_timeline: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_resume(&Host, tween_timeline)
}

#[napi(js_name = "og_tween_timeline_reverse")]
pub fn og_tween_timeline_reverse(env: Env, tween_timeline: u32, from: Option<crate::NodeBytes>) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_reverse(&Host, tween_timeline, from)
}

#[napi(js_name = "og_tween_timeline_restart")]
pub fn og_tween_timeline_restart(env: Env, tween_timeline: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_restart(&Host, tween_timeline)
}

#[napi(js_name = "og_tween_timeline_seek")]
pub fn og_tween_timeline_seek(env: Env, tween_timeline: u32, position: crate::NodeBytes) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_seek(&Host, tween_timeline, position)
}

#[napi(js_name = "og_tween_timeline_progress")]
pub fn og_tween_timeline_progress(env: Env, tween_timeline: u32, value: Option<f64>) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_progress(&Host, tween_timeline, value)
}

#[napi(js_name = "og_tween_timeline_time")]
pub fn og_tween_timeline_time(env: Env, tween_timeline: u32) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_time(&Host, tween_timeline)
}

#[napi(js_name = "og_tween_timeline_duration")]
pub fn og_tween_timeline_duration(env: Env, tween_timeline: u32) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_duration(&Host, tween_timeline)
}

#[napi(js_name = "og_tween_timeline_time_scale")]
pub fn og_tween_timeline_time_scale(env: Env, tween_timeline: u32, value: Option<f64>) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_time_scale(&Host, tween_timeline, value)
}

#[napi(js_name = "og_tween_timeline_is_active")]
pub fn og_tween_timeline_is_active(env: Env, tween_timeline: u32) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_is_active(&Host, tween_timeline)
}

#[napi(js_name = "og_tween_timeline_kill")]
pub fn og_tween_timeline_kill(env: Env, tween_timeline: u32) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline_kill(&Host, tween_timeline)
}

#[napi(js_name = "og_tween_to")]
pub fn og_tween_to(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_to(&Host, world, desc)
}

#[napi(js_name = "og_tween_from")]
pub fn og_tween_from(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_from(&Host, world, desc)
}

#[napi(js_name = "og_tween_from_to")]
pub fn og_tween_from_to(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_from_to(&Host, world, desc)
}

#[napi(js_name = "og_tween_sequence")]
pub fn og_tween_sequence(env: Env, world: u32, steps: crate::NodeBytes, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_sequence(&Host, world, steps, desc)
}

#[napi(js_name = "og_tween_parallel")]
pub fn og_tween_parallel(env: Env, world: u32, tweens: crate::NodeBytes, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_parallel(&Host, world, tweens, desc)
}

#[napi(js_name = "og_tween_timeline")]
pub fn og_tween_timeline(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_timeline(&Host, world, desc)
}

#[napi(js_name = "og_tween_cancel")]
pub fn og_tween_cancel(env: Env, world: u32, tween: f64) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_cancel(&Host, world, tween)
}

#[napi(js_name = "og_tween_cancel_entity")]
pub fn og_tween_cancel_entity(env: Env, world: u32, entity: f64) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_cancel_entity(&Host, world, entity)
}

#[napi(js_name = "og_tween_active")]
pub fn og_tween_active(env: Env, world: u32, tween: f64) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_active(&Host, world, tween)
}

#[napi(js_name = "og_tween_squash")]
pub fn og_tween_squash(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_squash(&Host, world, desc)
}

#[napi(js_name = "og_tween_flash")]
pub fn og_tween_flash(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TweenApi>::og_tween_flash(&Host, world, desc)
}

#[napi(js_name = "og_tilemap_set_tile")]
pub fn og_tilemap_set_tile(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TilemapApi>::og_tilemap_set_tile(&Host, world, desc)
}

#[napi(js_name = "og_tilemap_fill")]
pub fn og_tilemap_fill(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TilemapApi>::og_tilemap_fill(&Host, world, desc)
}

#[napi(js_name = "og_tilemap_create")]
pub fn og_tilemap_create(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TilemapApi>::og_tilemap_create(&Host, world, desc)
}

#[napi(js_name = "og_tilemap_resize")]
pub fn og_tilemap_resize(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TilemapApi>::og_tilemap_resize(&Host, world, desc)
}

#[napi(js_name = "og_tilemap_neighbours")]
pub fn og_tilemap_neighbours(env: Env, world: u32, map: f64, x: u32, y: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TilemapApi>::og_tilemap_neighbours(&Host, world, map, x, y)
}

#[napi(js_name = "og_tilemap_get_tile")]
pub fn og_tilemap_get_tile(env: Env, world: u32, entity: f64, layer: String, x: u32, y: u32) -> i32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as TilemapApi>::og_tilemap_get_tile(&Host, world, entity, layer, x, y)
}

#[napi(js_name = "og_tilemap_cell_at")]
pub fn og_tilemap_cell_at(env: Env, world: u32, entity: f64, point: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TilemapApi>::og_tilemap_cell_at(&Host, world, entity, point)
}

#[napi(js_name = "og_tilemap_cell_center")]
pub fn og_tilemap_cell_center(env: Env, world: u32, entity: f64, x: u32, y: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TilemapApi>::og_tilemap_cell_center(&Host, world, entity, x, y)
}

#[napi(js_name = "og_audio_play_feedback")]
pub fn og_audio_play_feedback(env: Env, world: u32, sound: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AudioApi>::og_audio_play_feedback(&Host, world, sound, desc)
}

#[napi(js_name = "og_audio_create_sound")]
pub fn og_audio_create_sound(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AudioApi>::og_audio_create_sound(&Host, world, desc)
}

#[napi(js_name = "og_audio_synth")]
pub fn og_audio_synth(env: Env, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AudioApi>::og_audio_synth(&Host, desc)
}

#[napi(js_name = "og_audio_create_synth_sound")]
pub fn og_audio_create_synth_sound(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AudioApi>::og_audio_create_synth_sound(&Host, world, desc)
}

#[napi(js_name = "og_audio_output_latency")]
pub fn og_audio_output_latency(env: Env, world: u32) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as AudioApi>::og_audio_output_latency(&Host, world)
}

#[napi(js_name = "og_nav_grid")]
pub fn og_nav_grid(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_grid(&Host, world, desc)
}

#[napi(js_name = "og_nav_grid_from_tilemap")]
pub fn og_nav_grid_from_tilemap(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_grid_from_tilemap(&Host, world, desc)
}

#[napi(js_name = "og_nav_set_cost")]
pub fn og_nav_set_cost(env: Env, world: u32, grid: f64, x: u32, y: u32, cost: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_set_cost(&Host, world, grid, x, y, cost)
}

#[napi(js_name = "og_nav_cell_at")]
pub fn og_nav_cell_at(env: Env, world: u32, grid: f64, point: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_cell_at(&Host, world, grid, point)
}

#[napi(js_name = "og_nav_find_path")]
pub fn og_nav_find_path(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_find_path(&Host, world, desc)
}

#[napi(js_name = "og_nav_flow_field")]
pub fn og_nav_flow_field(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_flow_field(&Host, world, desc)
}

#[napi(js_name = "og_nav_set_flow_targets")]
pub fn og_nav_set_flow_targets(env: Env, world: u32, field: f64, targets: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_set_flow_targets(&Host, world, field, targets)
}

#[napi(js_name = "og_nav_flow_at")]
pub fn og_nav_flow_at(env: Env, world: u32, field: f64, point: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_flow_at(&Host, world, field, point)
}

#[napi(js_name = "og_nav_load")]
pub fn og_nav_load(env: Env, world: u32, path: String, profile: Option<String>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_load(&Host, world, path, profile)
}

#[napi(js_name = "og_nav_build")]
pub fn og_nav_build(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_build(&Host, world, desc)
}

#[napi(js_name = "og_nav_set_obstacle")]
pub fn og_nav_set_obstacle(env: Env, world: u32, mesh: f64, id: u32, obstacle: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_set_obstacle(&Host, world, mesh, id, obstacle)
}

#[napi(js_name = "og_nav_carve")]
pub fn og_nav_carve(env: Env, world: u32, mesh: f64, id: u32, shape: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_carve(&Host, world, mesh, id, shape)
}

#[napi(js_name = "og_nav_set_area")]
pub fn og_nav_set_area(env: Env, world: u32, mesh: f64, id: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_set_area(&Host, world, mesh, id, desc)
}

#[napi(js_name = "og_nav_set_link")]
pub fn og_nav_set_link(env: Env, world: u32, mesh: f64, id: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_set_link(&Host, world, mesh, id, desc)
}

#[napi(js_name = "og_nav_set_link_open")]
pub fn og_nav_set_link_open(env: Env, world: u32, mesh: f64, id: u32, open: bool) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_set_link_open(&Host, world, mesh, id, open)
}

#[napi(js_name = "og_nav_finish_link")]
pub fn og_nav_finish_link(env: Env, world: u32, entity: f64) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_finish_link(&Host, world, entity)
}

#[napi(js_name = "og_nav_nearest")]
pub fn og_nav_nearest(env: Env, world: u32, mesh: f64, point: crate::NodeBytes, extent: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_nearest(&Host, world, mesh, point, extent)
}

#[napi(js_name = "og_nav_path_of")]
pub fn og_nav_path_of(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NavApi>::og_nav_path_of(&Host, world, entity)
}

#[napi(js_name = "og_ai_load")]
pub fn og_ai_load(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AiApi>::og_ai_load(&Host, world, path)
}

#[napi(js_name = "og_ai_create")]
pub fn og_ai_create(env: Env, world: u32, definition: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AiApi>::og_ai_create(&Host, world, definition)
}

#[napi(js_name = "og_ai_get")]
pub fn og_ai_get(env: Env, world: u32, entity: f64, key: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AiApi>::og_ai_get(&Host, world, entity, key)
}

#[napi(js_name = "og_ai_set")]
pub fn og_ai_set(env: Env, world: u32, entity: f64, key: String, value: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AiApi>::og_ai_set(&Host, world, entity, key, value)
}

#[napi(js_name = "og_ai_restart")]
pub fn og_ai_restart(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AiApi>::og_ai_restart(&Host, world, entity)
}

#[napi(js_name = "og_ai_finish")]
pub fn og_ai_finish(env: Env, world: u32, entity: f64, success: bool, action: Option<String>) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as AiApi>::og_ai_finish(&Host, world, entity, success, action)
}

#[napi(js_name = "og_ai_noise")]
pub fn og_ai_noise(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AiApi>::og_ai_noise(&Host, world, desc)
}

#[napi(js_name = "og_ai_describe")]
pub fn og_ai_describe(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as AiApi>::og_ai_describe(&Host, world, entity)
}

#[napi(js_name = "og_story_set_saliency")]
pub fn og_story_set_saliency(env: Env, world: u32, strategy: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_set_saliency(&Host, world, strategy)
}

#[napi(js_name = "og_story_load")]
pub fn og_story_load(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_load(&Host, world, path)
}

#[napi(js_name = "og_story_start")]
pub fn og_story_start(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_start(&Host, world, desc)
}

#[napi(js_name = "og_story_view")]
pub fn og_story_view(env: Env, world: u32, conversation: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_view(&Host, world, conversation)
}

#[napi(js_name = "og_story_graph")]
pub fn og_story_graph(env: Env, world: u32, dialogue: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_graph(&Host, world, dialogue)
}

#[napi(js_name = "og_story_history")]
pub fn og_story_history(env: Env, world: u32, conversation: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_history(&Host, world, conversation)
}

#[napi(js_name = "og_story_conversations")]
pub fn og_story_conversations(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_conversations(&Host, world)
}

#[napi(js_name = "og_story_advance")]
pub fn og_story_advance(env: Env, world: u32, conversation: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_advance(&Host, world, conversation)
}

#[napi(js_name = "og_story_choose")]
pub fn og_story_choose(env: Env, world: u32, conversation: u32, index: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_choose(&Host, world, conversation, index)
}

#[napi(js_name = "og_story_stop")]
pub fn og_story_stop(env: Env, world: u32, conversation: u32) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_stop(&Host, world, conversation)
}

#[napi(js_name = "og_story_bark")]
pub fn og_story_bark(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_bark(&Host, world, desc)
}

#[napi(js_name = "og_story_ambient")]
pub fn og_story_ambient(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_ambient(&Host, world, desc)
}

#[napi(js_name = "og_story_barks")]
pub fn og_story_barks(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_barks(&Host, world)
}

#[napi(js_name = "og_story_get")]
pub fn og_story_get(env: Env, world: u32, name: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_get(&Host, world, name)
}

#[napi(js_name = "og_story_set")]
pub fn og_story_set(env: Env, world: u32, name: String, value: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_set(&Host, world, name, value)
}

#[napi(js_name = "og_story_reset")]
pub fn og_story_reset(env: Env, world: u32) {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_reset(&Host, world)
}

#[napi(js_name = "og_story_start_quest")]
pub fn og_story_start_quest(env: Env, world: u32, id: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_start_quest(&Host, world, id)
}

#[napi(js_name = "og_story_progress")]
pub fn og_story_progress(env: Env, world: u32, quest: String, objective: String, amount: Option<u32>) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_progress(&Host, world, quest, objective, amount)
}

#[napi(js_name = "og_story_set_stage")]
pub fn og_story_set_stage(env: Env, world: u32, quest: String, stage: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_set_stage(&Host, world, quest, stage)
}

#[napi(js_name = "og_story_complete_quest")]
pub fn og_story_complete_quest(env: Env, world: u32, quest: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_complete_quest(&Host, world, quest)
}

#[napi(js_name = "og_story_fail_quest")]
pub fn og_story_fail_quest(env: Env, world: u32, quest: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_fail_quest(&Host, world, quest)
}

#[napi(js_name = "og_story_quest")]
pub fn og_story_quest(env: Env, world: u32, id: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_quest(&Host, world, id)
}

#[napi(js_name = "og_story_quests")]
pub fn og_story_quests(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_quests(&Host, world)
}

#[napi(js_name = "og_story_track")]
pub fn og_story_track(env: Env, world: u32, id: String, on: bool) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_track(&Host, world, id, on)
}

#[napi(js_name = "og_story_mark_seen")]
pub fn og_story_mark_seen(env: Env, world: u32, id: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_mark_seen(&Host, world, id)
}

#[napi(js_name = "og_story_mark")]
pub fn og_story_mark(env: Env, world: u32, id: String, desc: Option<crate::NodeBytes>) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as StoryApi>::og_story_mark(&Host, world, id, desc)
}

#[napi(js_name = "og_platform_store_get")]
pub fn og_platform_store_get(env: Env, world: u32, key: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_store_get(&Host, world, key)
}

#[napi(js_name = "og_platform_store_set")]
pub fn og_platform_store_set(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_store_set(&Host, world, desc)
}

#[napi(js_name = "og_platform_catalog_head")]
pub fn og_platform_catalog_head(env: Env, world: u32, catalog: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_catalog_head(&Host, world, catalog)
}

#[napi(js_name = "og_platform_store_list")]
pub fn og_platform_store_list(env: Env, world: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_store_list(&Host, world)
}

#[napi(js_name = "og_platform_leaderboard_submit")]
pub fn og_platform_leaderboard_submit(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_leaderboard_submit(&Host, world, desc)
}

#[napi(js_name = "og_platform_leaderboard_top")]
pub fn og_platform_leaderboard_top(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_leaderboard_top(&Host, world, desc)
}

#[napi(js_name = "og_platform_leaderboard_around")]
pub fn og_platform_leaderboard_around(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_leaderboard_around(&Host, world, desc)
}

#[napi(js_name = "og_platform_telemetry")]
pub fn og_platform_telemetry(env: Env, world: u32, name: String, attrs: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_telemetry(&Host, world, name, attrs)
}

#[napi(js_name = "og_platform_point")]
pub fn og_platform_point(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_point(&Host, world, desc)
}

#[napi(js_name = "og_platform_ai_mark")]
pub fn og_platform_ai_mark(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_ai_mark(&Host, world, desc)
}

#[napi(js_name = "og_platform_load_settings")]
pub fn og_platform_load_settings(env: Env, world: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_load_settings(&Host, world)
}

#[napi(js_name = "og_platform_save_settings")]
pub fn og_platform_save_settings(env: Env, world: u32, value: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_save_settings(&Host, world, value)
}

#[napi(js_name = "og_platform_save_slot")]
pub fn og_platform_save_slot(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_save_slot(&Host, world, desc)
}

#[napi(js_name = "og_platform_load_slot")]
pub fn og_platform_load_slot(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_load_slot(&Host, world, desc)
}

#[napi(js_name = "og_platform_products")]
pub fn og_platform_products(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_products(&Host, world, desc)
}

#[napi(js_name = "og_platform_purchase")]
pub fn og_platform_purchase(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_purchase(&Host, world, desc)
}

#[napi(js_name = "og_platform_entitlements")]
pub fn og_platform_entitlements(env: Env, world: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_entitlements(&Host, world)
}

#[napi(js_name = "og_platform_consume")]
pub fn og_platform_consume(env: Env, world: u32, purchase: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_consume(&Host, world, purchase)
}

#[napi(js_name = "og_platform_grant")]
pub fn og_platform_grant(env: Env, world: u32, purchase: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_grant(&Host, world, purchase)
}

#[napi(js_name = "og_platform_granted")]
pub fn og_platform_granted(env: Env, world: u32, purchase: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_granted(&Host, world, purchase)
}

#[napi(js_name = "og_platform_ad_ready")]
pub fn og_platform_ad_ready(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_ad_ready(&Host, world, desc)
}

#[napi(js_name = "og_platform_show_ad")]
pub fn og_platform_show_ad(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_show_ad(&Host, world, desc)
}

#[napi(js_name = "og_platform_achievement_unlock")]
pub fn og_platform_achievement_unlock(env: Env, world: u32, id: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_achievement_unlock(&Host, world, id)
}

#[napi(js_name = "og_platform_achievement_progress")]
pub fn og_platform_achievement_progress(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_achievement_progress(&Host, world, desc)
}

#[napi(js_name = "og_platform_achievements")]
pub fn og_platform_achievements(env: Env, world: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_achievements(&Host, world)
}

#[napi(js_name = "og_platform_player")]
pub fn og_platform_player(env: Env, world: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_player(&Host, world)
}

#[napi(js_name = "og_platform_friends")]
pub fn og_platform_friends(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_friends(&Host, world, desc)
}

#[napi(js_name = "og_platform_invite_send")]
pub fn og_platform_invite_send(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_invite_send(&Host, world, desc)
}

#[napi(js_name = "og_platform_invites")]
pub fn og_platform_invites(env: Env, world: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_invites(&Host, world)
}

#[napi(js_name = "og_platform_share")]
pub fn og_platform_share(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_share(&Host, world, desc)
}

#[napi(js_name = "og_platform_supports")]
pub fn og_platform_supports(env: Env, world: u32, method: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_supports(&Host, world, method)
}

#[napi(js_name = "og_platform_notice")]
pub fn og_platform_notice(env: Env, world: u32, notice: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_notice(&Host, world, notice)
}

#[napi(js_name = "og_platform_result")]
pub fn og_platform_result(env: Env, world: u32, request: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_result(&Host, world, request)
}

#[napi(js_name = "og_platform_info")]
pub fn og_platform_info(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_info(&Host, world)
}

#[napi(js_name = "og_platform_journal")]
pub fn og_platform_journal(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_journal(&Host, world)
}

#[napi(js_name = "og_platform_now")]
pub fn og_platform_now(env: Env, world: u32) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_now(&Host, world)
}

#[napi(js_name = "og_platform_room_create")]
pub fn og_platform_room_create(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_room_create(&Host, world, desc)
}

#[napi(js_name = "og_platform_room_join")]
pub fn og_platform_room_join(env: Env, world: u32, room: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_room_join(&Host, world, room)
}

#[napi(js_name = "og_platform_quick_play")]
pub fn og_platform_quick_play(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_quick_play(&Host, world, desc)
}

#[napi(js_name = "og_platform_room_leave")]
pub fn og_platform_room_leave(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_room_leave(&Host, world)
}

#[napi(js_name = "og_platform_room_send")]
pub fn og_platform_room_send(env: Env, world: u32, data: crate::NodeBytes, to: Option<u32>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_room_send(&Host, world, data, to)
}

#[napi(js_name = "og_platform_room_peers")]
pub fn og_platform_room_peers(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_room_peers(&Host, world)
}

#[napi(js_name = "og_platform_room_info")]
pub fn og_platform_room_info(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_room_info(&Host, world)
}

#[napi(js_name = "og_platform_room_message")]
pub fn og_platform_room_message(env: Env, world: u32, message: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlatformApi>::og_platform_room_message(&Host, world, message)
}

#[napi(js_name = "og_server_query")]
pub fn og_server_query(env: Env, world: u32, method: String, args: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ServerApi>::og_server_query(&Host, world, method, args)
}

#[napi(js_name = "og_server_mutate")]
pub fn og_server_mutate(env: Env, world: u32, method: String, args: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ServerApi>::og_server_mutate(&Host, world, method, args)
}

#[napi(js_name = "og_server_action")]
pub fn og_server_action(env: Env, world: u32, method: String, args: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ServerApi>::og_server_action(&Host, world, method, args)
}

#[napi(js_name = "og_server_result")]
pub fn og_server_result(env: Env, world: u32, request: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ServerApi>::og_server_result(&Host, world, request)
}

#[napi(js_name = "og_server_notice")]
pub fn og_server_notice(env: Env, world: u32, notice: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ServerApi>::og_server_notice(&Host, world, notice)
}

#[napi(js_name = "og_server_info")]
pub fn og_server_info(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ServerApi>::og_server_info(&Host, world)
}

#[napi(js_name = "og_i18n_load")]
pub fn og_i18n_load(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as I18nApi>::og_i18n_load(&Host, world, path)
}

#[napi(js_name = "og_i18n_set_locale")]
pub fn og_i18n_set_locale(env: Env, world: u32, locale: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as I18nApi>::og_i18n_set_locale(&Host, world, locale)
}

#[napi(js_name = "og_i18n_locale")]
pub fn og_i18n_locale(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as I18nApi>::og_i18n_locale(&Host, world)
}

#[napi(js_name = "og_i18n_t")]
pub fn og_i18n_t(env: Env, world: u32, key: String, args: Option<crate::NodeBytes>) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as I18nApi>::og_i18n_t(&Host, world, key, args)
}

#[napi(js_name = "og_i18n_has")]
pub fn og_i18n_has(env: Env, world: u32, key: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as I18nApi>::og_i18n_has(&Host, world, key)
}

#[napi(js_name = "og_i18n_format_number")]
pub fn og_i18n_format_number(env: Env, world: u32, value: f64, format: Option<crate::NodeBytes>) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as I18nApi>::og_i18n_format_number(&Host, world, value, format)
}

#[napi(js_name = "og_i18n_format_compact")]
pub fn og_i18n_format_compact(env: Env, world: u32, value: f64, decimals: Option<u32>) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as I18nApi>::og_i18n_format_compact(&Host, world, value, decimals)
}

#[napi(js_name = "og_i18n_format_currency")]
pub fn og_i18n_format_currency(env: Env, world: u32, amount: f64, currency: String) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as I18nApi>::og_i18n_format_currency(&Host, world, amount, currency)
}

#[napi(js_name = "og_i18n_format_date")]
pub fn og_i18n_format_date(env: Env, world: u32, time_ms: f64, format: Option<crate::NodeBytes>) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as I18nApi>::og_i18n_format_date(&Host, world, time_ms, format)
}

#[napi(js_name = "og_i18n_format_time")]
pub fn og_i18n_format_time(env: Env, world: u32, time_ms: f64, format: Option<crate::NodeBytes>) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as I18nApi>::og_i18n_format_time(&Host, world, time_ms, format)
}

#[napi(js_name = "og_i18n_format_duration")]
pub fn og_i18n_format_duration(env: Env, world: u32, seconds: f64, style: Option<String>) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as I18nApi>::og_i18n_format_duration(&Host, world, seconds, style)
}

#[napi(js_name = "og_ui_configure")]
pub fn og_ui_configure(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_configure(&Host, world, desc)
}

#[napi(js_name = "og_ui_viewport")]
pub fn og_ui_viewport(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_viewport(&Host, world)
}

#[napi(js_name = "og_ui_theme")]
pub fn og_ui_theme(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_theme(&Host, world)
}

#[napi(js_name = "og_ui_layout")]
pub fn og_ui_layout(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_layout(&Host, world)
}

#[napi(js_name = "og_ui_frame_pointer")]
pub fn og_ui_frame_pointer(env: Env) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_frame_pointer(&Host)
}

#[napi(js_name = "og_ui_frame_cursor")]
pub fn og_ui_frame_cursor(env: Env) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_frame_cursor(&Host)
}

#[napi(js_name = "og_ui_frame_viewport")]
pub fn og_ui_frame_viewport(env: Env) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_frame_viewport(&Host)
}

#[napi(js_name = "og_ui_node_rect")]
pub fn og_ui_node_rect(env: Env, world: u32, node: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_node_rect(&Host, world, node)
}

#[napi(js_name = "og_ui_has_icon")]
pub fn og_ui_has_icon(env: Env, name: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_has_icon(&Host, name)
}

#[napi(js_name = "og_ui_seconds")]
pub fn og_ui_seconds(env: Env) -> f64 {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_seconds(&Host)
}

#[napi(js_name = "og_ui_frame_direction")]
pub fn og_ui_frame_direction(env: Env) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_frame_direction(&Host)
}

#[napi(js_name = "og_ui_frame_theme")]
pub fn og_ui_frame_theme(env: Env) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_frame_theme(&Host)
}

#[napi(js_name = "og_ui_frame_layout")]
pub fn og_ui_frame_layout(env: Env) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_frame_layout(&Host)
}

#[napi(js_name = "og_ui_set_virtual_cursor")]
pub fn og_ui_set_virtual_cursor(env: Env, desc: crate::NodeBytes) {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_set_virtual_cursor(&Host, desc)
}

#[napi(js_name = "og_ui_virtual_cursor")]
pub fn og_ui_virtual_cursor(env: Env) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_virtual_cursor(&Host)
}

#[napi(js_name = "og_ui_feedback")]
pub fn og_ui_feedback(env: Env, event: String, rise: f64) {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_feedback(&Host, event, rise)
}

#[napi(js_name = "og_ui_set_haptics")]
pub fn og_ui_set_haptics(env: Env, intensity: f64) {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_set_haptics(&Host, intensity)
}

#[napi(js_name = "og_ui_tick")]
pub fn og_ui_tick(env: Env) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_tick(&Host)
}

#[napi(js_name = "og_ui_preview_viewport")]
pub fn og_ui_preview_viewport(env: Env, world: u32, viewport: crate::NodeBytes) {
    let _env = crate::EnvScope::enter(&env);
    <Host as UiApi>::og_ui_preview_viewport(&Host, world, viewport)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_commands_register")]
pub fn og_commands_register(env: Env, name: String, handler: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as CommandsApi>::og_commands_register(&Host, name, handler, desc)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_commands_parse")]
pub fn og_commands_parse(env: Env, script: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as CommandsApi>::og_commands_parse(&Host, script)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_commands_help")]
pub fn og_commands_help(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as CommandsApi>::og_commands_help(&Host, world)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_commands_schedule")]
pub fn og_commands_schedule(env: Env, world: u32, script: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as CommandsApi>::og_commands_schedule(&Host, world, script)
}

#[napi(js_name = "og_runtime_probe_get_engine_build")]
pub fn og_runtime_probe_get_engine_build(env: Env, runtime_probe: u32) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_runtime_probe_get_engine_build(&Host, runtime_probe)
}

#[napi(js_name = "og_runtime_probe_tick")]
pub fn og_runtime_probe_tick(env: Env, runtime_probe: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_runtime_probe_tick(&Host, runtime_probe)
}

#[napi(js_name = "og_runtime_probe_state")]
pub fn og_runtime_probe_state(env: Env, runtime_probe: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_runtime_probe_state(&Host, runtime_probe)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_runtime_probe_advance")]
pub fn og_runtime_probe_advance(env: Env, runtime_probe: u32, steps: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_runtime_probe_advance(&Host, runtime_probe, steps)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_runtime_probe_pause")]
pub fn og_runtime_probe_pause(env: Env, runtime_probe: u32) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_runtime_probe_pause(&Host, runtime_probe)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_runtime_probe_resume")]
pub fn og_runtime_probe_resume(env: Env, runtime_probe: u32) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_runtime_probe_resume(&Host, runtime_probe)
}

#[napi(js_name = "og_runtime_probe_input")]
pub fn og_runtime_probe_input(env: Env, runtime_probe: u32, event: crate::NodeBytes) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_runtime_probe_input(&Host, runtime_probe, event)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_runtime_probe_accepted")]
pub fn og_runtime_probe_accepted(env: Env, runtime_probe: u32) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_runtime_probe_accepted(&Host, runtime_probe)
}

#[napi(js_name = "og_runtime_probe_pick")]
pub fn og_runtime_probe_pick(env: Env, runtime_probe: u32, x: f64, y: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_runtime_probe_pick(&Host, runtime_probe, x, y)
}

#[napi(js_name = "og_runtime_probe_entity")]
pub fn og_runtime_probe_entity(env: Env, runtime_probe: u32, id: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_runtime_probe_entity(&Host, runtime_probe, id)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_runtime_probe_bounds")]
pub fn og_runtime_probe_bounds(env: Env, runtime_probe: u32, id: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_runtime_probe_bounds(&Host, runtime_probe, id)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_runtime_probe_patch")]
pub fn og_runtime_probe_patch(env: Env, runtime_probe: u32, id: String, parameter: String, value: crate::NodeBytes) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_runtime_probe_patch(&Host, runtime_probe, id, parameter, value)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_runtime_probe_run")]
pub fn og_runtime_probe_run(env: Env, runtime_probe: u32, program: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_runtime_probe_run(&Host, runtime_probe, program)
}

#[napi(js_name = "og_engine_probe_hello")]
pub fn og_engine_probe_hello(env: Env, engine_probe: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_hello(&Host, engine_probe)
}

#[napi(js_name = "og_engine_probe_capture")]
pub fn og_engine_probe_capture(env: Env, engine_probe: u32, width: Option<u32>, height: Option<u32>, fit: Option<u32>, region: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_capture(&Host, engine_probe, width, height, fit, region)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_capture_views")]
pub fn og_engine_probe_capture_views(env: Env, engine_probe: u32, views: crate::NodeBytes, width: Option<u32>, height: Option<u32>, fit: Option<u32>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_capture_views(&Host, engine_probe, views, width, height, fit)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_visible")]
pub fn og_engine_probe_visible(env: Env, engine_probe: u32, id: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_visible(&Host, engine_probe, id)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_marks")]
pub fn og_engine_probe_marks(env: Env, engine_probe: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_marks(&Host, engine_probe, desc)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_timeline")]
pub fn og_engine_probe_timeline(env: Env, engine_probe: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_timeline(&Host, engine_probe)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_sweep")]
pub fn og_engine_probe_sweep(env: Env, engine_probe: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_sweep(&Host, engine_probe, desc)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_reload")]
pub fn og_engine_probe_reload(env: Env, engine_probe: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_reload(&Host, engine_probe)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_snapshot")]
pub fn og_engine_probe_snapshot(env: Env, engine_probe: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_snapshot(&Host, engine_probe)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_restore")]
pub fn og_engine_probe_restore(env: Env, engine_probe: u32, id: String) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_restore(&Host, engine_probe, id)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_dump")]
pub fn og_engine_probe_dump(env: Env, engine_probe: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_dump(&Host, engine_probe, desc)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_commands")]
pub fn og_engine_probe_commands(env: Env, engine_probe: u32, script: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_commands(&Host, engine_probe, script)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_listen")]
pub fn og_engine_probe_listen(env: Env, engine_probe: u32, seconds: Option<f64>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_listen(&Host, engine_probe, seconds)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_memory")]
pub fn og_engine_probe_memory(env: Env, engine_probe: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_memory(&Host, engine_probe)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_describe")]
pub fn og_engine_probe_describe(env: Env, engine_probe: u32, joints: Option<String>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_describe(&Host, engine_probe, joints)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_expect")]
pub fn og_engine_probe_expect(env: Env, engine_probe: u32, what: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_expect(&Host, engine_probe, what)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_expectations")]
pub fn og_engine_probe_expectations(env: Env, engine_probe: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_expectations(&Host, engine_probe)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_assertions")]
pub fn og_engine_probe_assertions(env: Env, engine_probe: u32, take: Option<bool>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_assertions(&Host, engine_probe, take)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_assertion_events")]
pub fn og_engine_probe_assertion_events(env: Env, engine_probe: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_assertion_events(&Host, engine_probe)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_observe")]
pub fn og_engine_probe_observe(env: Env, engine_probe: u32, records: Option<crate::NodeBytes>, types: Option<bool>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_observe(&Host, engine_probe, records, types)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_pick_ui")]
pub fn og_engine_probe_pick_ui(env: Env, engine_probe: u32, x: f64, y: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_pick_ui(&Host, engine_probe, x, y)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_ui")]
pub fn og_engine_probe_ui(env: Env, engine_probe: u32, within: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_ui(&Host, engine_probe, within)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_ui_act")]
pub fn og_engine_probe_ui_act(env: Env, engine_probe: u32, request: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_ui_act(&Host, engine_probe, request)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_logs")]
pub fn og_engine_probe_logs(env: Env, engine_probe: u32, take: Option<bool>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_logs(&Host, engine_probe, take)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_set")]
pub fn og_engine_probe_set(env: Env, engine_probe: u32, target: String, value: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_set(&Host, engine_probe, target, value)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_engine_probe_get")]
pub fn og_engine_probe_get(env: Env, engine_probe: u32, target: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as ProbeApi>::og_engine_probe_get(&Host, engine_probe, target)
}

#[napi(js_name = "og_terrain_load")]
pub fn og_terrain_load(env: Env, world: u32, path: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TerrainApi>::og_terrain_load(&Host, world, path)
}

#[napi(js_name = "og_terrain_create")]
pub fn og_terrain_create(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TerrainApi>::og_terrain_create(&Host, world, desc)
}

#[napi(js_name = "og_terrain_sample")]
pub fn og_terrain_sample(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TerrainApi>::og_terrain_sample(&Host, world, desc)
}

#[napi(js_name = "og_terrain_bounds")]
pub fn og_terrain_bounds(env: Env, world: u32, data: f64, origin: Option<crate::NodeBytes>, quaternion: Option<crate::NodeBytes>, scale: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TerrainApi>::og_terrain_bounds(&Host, world, data, origin, quaternion, scale)
}

#[napi(js_name = "og_terrain_edit")]
pub fn og_terrain_edit(env: Env, world: u32, data: f64, brush: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TerrainApi>::og_terrain_edit(&Host, world, data, brush)
}

#[napi(js_name = "og_terrain_stamp")]
pub fn og_terrain_stamp(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TerrainApi>::og_terrain_stamp(&Host, world, desc)
}

#[napi(js_name = "og_terrain_unstamp")]
pub fn og_terrain_unstamp(env: Env, world: u32, data: f64, stamp: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TerrainApi>::og_terrain_unstamp(&Host, world, data, stamp)
}

#[napi(js_name = "og_terrain_layer")]
pub fn og_terrain_layer(env: Env, world: u32, data: f64, index: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TerrainApi>::og_terrain_layer(&Host, world, data, index)
}

#[napi(js_name = "og_terrain_set_layer")]
pub fn og_terrain_set_layer(env: Env, world: u32, data: f64, index: u32, layer: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TerrainApi>::og_terrain_set_layer(&Host, world, data, index, layer)
}

#[napi(js_name = "og_stream_status")]
pub fn og_stream_status(env: Env, world: u32, group: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StreamApi>::og_stream_status(&Host, world, group)
}

#[napi(js_name = "og_stream_request")]
pub fn og_stream_request(env: Env, world: u32, group: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StreamApi>::og_stream_request(&Host, world, group)
}

#[napi(js_name = "og_stream_release")]
pub fn og_stream_release(env: Env, world: u32, group: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StreamApi>::og_stream_release(&Host, world, group)
}

#[napi(js_name = "og_stream_budget")]
pub fn og_stream_budget(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StreamApi>::og_stream_budget(&Host, world)
}

#[napi(js_name = "og_stream_set_budget")]
pub fn og_stream_set_budget(env: Env, world: u32, bytes: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as StreamApi>::og_stream_set_budget(&Host, world, bytes)
}

#[napi(js_name = "og_video_capabilities")]
pub fn og_video_capabilities(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as VideoApi>::og_video_capabilities(&Host, world)
}

#[napi(js_name = "og_video_set_quality")]
pub fn og_video_set_quality(env: Env, world: u32, quality: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as VideoApi>::og_video_set_quality(&Host, world, quality)
}

#[napi(js_name = "og_video_buffering")]
pub fn og_video_buffering(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as VideoApi>::og_video_buffering(&Host, world)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_debug_line")]
pub fn og_debug_line(env: Env, world: u32, from: crate::NodeBytes, to: crate::NodeBytes, desc: Option<crate::NodeBytes>) {
    let _env = crate::EnvScope::enter(&env);
    <Host as DebugApi>::og_debug_line(&Host, world, from, to, desc)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_debug_box")]
pub fn og_debug_box(env: Env, world: u32, center: crate::NodeBytes, size: crate::NodeBytes, desc: Option<crate::NodeBytes>) {
    let _env = crate::EnvScope::enter(&env);
    <Host as DebugApi>::og_debug_box(&Host, world, center, size, desc)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_debug_sphere")]
pub fn og_debug_sphere(env: Env, world: u32, center: crate::NodeBytes, radius: f64, desc: Option<crate::NodeBytes>) {
    let _env = crate::EnvScope::enter(&env);
    <Host as DebugApi>::og_debug_sphere(&Host, world, center, radius, desc)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_debug_arrow")]
pub fn og_debug_arrow(env: Env, world: u32, from: crate::NodeBytes, to: crate::NodeBytes, desc: Option<crate::NodeBytes>) {
    let _env = crate::EnvScope::enter(&env);
    <Host as DebugApi>::og_debug_arrow(&Host, world, from, to, desc)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_debug_axes")]
pub fn og_debug_axes(env: Env, world: u32, position: crate::NodeBytes, size: f64, desc: Option<crate::NodeBytes>) {
    let _env = crate::EnvScope::enter(&env);
    <Host as DebugApi>::og_debug_axes(&Host, world, position, size, desc)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_debug_text")]
pub fn og_debug_text(env: Env, world: u32, position: crate::NodeBytes, text: String, desc: Option<crate::NodeBytes>) {
    let _env = crate::EnvScope::enter(&env);
    <Host as DebugApi>::og_debug_text(&Host, world, position, text, desc)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_debug_clear")]
pub fn og_debug_clear(env: Env, world: u32) {
    let _env = crate::EnvScope::enter(&env);
    <Host as DebugApi>::og_debug_clear(&Host, world)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_debug_set_view")]
pub fn og_debug_set_view(env: Env, world: u32, view: String) {
    let _env = crate::EnvScope::enter(&env);
    <Host as DebugApi>::og_debug_set_view(&Host, world, view)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_debug_view")]
pub fn og_debug_view(env: Env, world: u32) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as DebugApi>::og_debug_view(&Host, world)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_debug_set_enabled")]
pub fn og_debug_set_enabled(env: Env, world: u32, enabled: bool) {
    let _env = crate::EnvScope::enter(&env);
    <Host as DebugApi>::og_debug_set_enabled(&Host, world, enabled)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_debug_enabled")]
pub fn og_debug_enabled(env: Env, world: u32) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as DebugApi>::og_debug_enabled(&Host, world)
}

#[cfg(not(feature = "publish"))]
#[napi(js_name = "og_assert_record")]
pub fn og_assert_record(env: Env, world: u32, record: crate::NodeBytes) -> u32 {
    let _env = crate::EnvScope::enter(&env);
    <Host as AssertApi>::og_assert_record(&Host, world, record)
}

#[napi(js_name = "og_path_create")]
pub fn og_path_create(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PathApi>::og_path_create(&Host, world, desc)
}

#[napi(js_name = "og_path_find")]
pub fn og_path_find(env: Env, world: u32, name: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PathApi>::og_path_find(&Host, world, name)
}

#[napi(js_name = "og_path_sample")]
pub fn og_path_sample(env: Env, world: u32, path: f64, t: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PathApi>::og_path_sample(&Host, world, path, t)
}

#[napi(js_name = "og_path_length")]
pub fn og_path_length(env: Env, world: u32, path: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PathApi>::og_path_length(&Host, world, path)
}

#[napi(js_name = "og_path_nearest")]
pub fn og_path_nearest(env: Env, world: u32, path: f64, point: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PathApi>::og_path_nearest(&Host, world, path, point)
}

#[napi(js_name = "og_timeline_captions")]
pub fn og_timeline_captions(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TimelineApi>::og_timeline_captions(&Host, world)
}

#[napi(js_name = "og_timeline_info")]
pub fn og_timeline_info(env: Env, world: u32, asset: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TimelineApi>::og_timeline_info(&Host, world, asset)
}

#[napi(js_name = "og_timeline_play")]
pub fn og_timeline_play(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TimelineApi>::og_timeline_play(&Host, world, entity)
}

#[napi(js_name = "og_timeline_pause")]
pub fn og_timeline_pause(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TimelineApi>::og_timeline_pause(&Host, world, entity)
}

#[napi(js_name = "og_timeline_seek")]
pub fn og_timeline_seek(env: Env, world: u32, entity: f64, time: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TimelineApi>::og_timeline_seek(&Host, world, entity, time)
}

#[napi(js_name = "og_timeline_stop")]
pub fn og_timeline_stop(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TimelineApi>::og_timeline_stop(&Host, world, entity)
}

#[napi(js_name = "og_net_submit")]
pub fn og_net_submit(env: Env, world: u32, input: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NetApi>::og_net_submit(&Host, world, input)
}

#[napi(js_name = "og_net_shape")]
pub fn og_net_shape(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NetApi>::og_net_shape(&Host, world, desc)
}

#[napi(js_name = "og_net_submit_input")]
pub fn og_net_submit_input(env: Env, world: u32, component: String, value: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NetApi>::og_net_submit_input(&Host, world, component, value)
}

#[napi(js_name = "og_net_command")]
pub fn og_net_command(env: Env, world: u32, component: String, value: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NetApi>::og_net_command(&Host, world, component, value)
}

#[napi(js_name = "og_net_commands")]
pub fn og_net_commands(env: Env, world: u32, component: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NetApi>::og_net_commands(&Host, world, component)
}

#[napi(js_name = "og_net_status")]
pub fn og_net_status(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NetApi>::og_net_status(&Host, world)
}

#[napi(js_name = "og_net_resimulating")]
pub fn og_net_resimulating(env: Env, world: u32) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as NetApi>::og_net_resimulating(&Host, world)
}

#[napi(js_name = "og_net_final_hash")]
pub fn og_net_final_hash(env: Env, world: u32, tick: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as NetApi>::og_net_final_hash(&Host, world, tick)
}

#[napi(js_name = "og_net_hash")]
pub fn og_net_hash(env: Env, world: u32) -> String {
    let _env = crate::EnvScope::enter(&env);
    <Host as NetApi>::og_net_hash(&Host, world)
}

#[napi(js_name = "og_shared_shape")]
pub fn og_shared_shape(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SharedApi>::og_shared_shape(&Host, world, desc)
}

#[napi(js_name = "og_shared_join")]
pub fn og_shared_join(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SharedApi>::og_shared_join(&Host, world, desc)
}

#[napi(js_name = "og_shared_leave")]
pub fn og_shared_leave(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SharedApi>::og_shared_leave(&Host, world)
}

#[napi(js_name = "og_shared_teleport")]
pub fn og_shared_teleport(env: Env, world: u32, position: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SharedApi>::og_shared_teleport(&Host, world, position)
}

#[napi(js_name = "og_shared_send")]
pub fn og_shared_send(env: Env, world: u32, component: String, value: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SharedApi>::og_shared_send(&Host, world, component, value)
}

#[napi(js_name = "og_shared_events")]
pub fn og_shared_events(env: Env, world: u32, component: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SharedApi>::og_shared_events(&Host, world, component)
}

#[napi(js_name = "og_shared_put")]
pub fn og_shared_put(env: Env, world: u32, key: String, component: String, value: crate::NodeBytes, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SharedApi>::og_shared_put(&Host, world, key, component, value, desc)
}

#[napi(js_name = "og_shared_remove")]
pub fn og_shared_remove(env: Env, world: u32, key: String, expect: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SharedApi>::og_shared_remove(&Host, world, key, expect)
}

#[napi(js_name = "og_shared_object")]
pub fn og_shared_object(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SharedApi>::og_shared_object(&Host, world, entity)
}

#[napi(js_name = "og_shared_remote")]
pub fn og_shared_remote(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SharedApi>::og_shared_remote(&Host, world, entity)
}

#[napi(js_name = "og_shared_status")]
pub fn og_shared_status(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SharedApi>::og_shared_status(&Host, world)
}

#[napi(js_name = "og_motion_pose")]
pub fn og_motion_pose(env: Env, world: u32, entity: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as MotionApi>::og_motion_pose(&Host, world, entity, desc)
}

#[napi(js_name = "og_motion_place")]
pub fn og_motion_place(env: Env, world: u32, entity: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as MotionApi>::og_motion_place(&Host, world, entity, desc)
}

#[napi(js_name = "og_motion_face")]
pub fn og_motion_face(env: Env, world: u32, entity: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as MotionApi>::og_motion_face(&Host, world, entity, desc)
}

#[napi(js_name = "og_motion_walk_to")]
pub fn og_motion_walk_to(env: Env, world: u32, entity: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as MotionApi>::og_motion_walk_to(&Host, world, entity, desc)
}

#[napi(js_name = "og_motion_jump")]
pub fn og_motion_jump(env: Env, world: u32, entity: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as MotionApi>::og_motion_jump(&Host, world, entity, desc)
}

#[napi(js_name = "og_motion_clear")]
pub fn og_motion_clear(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as MotionApi>::og_motion_clear(&Host, world, entity)
}

#[napi(js_name = "og_motion_look_at")]
pub fn og_motion_look_at(env: Env, world: u32, entity: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as MotionApi>::og_motion_look_at(&Host, world, entity, desc)
}

#[napi(js_name = "og_motion_react")]
pub fn og_motion_react(env: Env, world: u32, entity: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as MotionApi>::og_motion_react(&Host, world, entity, desc)
}

#[napi(js_name = "og_motion_status")]
pub fn og_motion_status(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as MotionApi>::og_motion_status(&Host, world, entity)
}

#[napi(js_name = "og_motion_capabilities")]
pub fn og_motion_capabilities(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as MotionApi>::og_motion_capabilities(&Host, world)
}

#[napi(js_name = "og_motion_set_backend")]
pub fn og_motion_set_backend(env: Env, world: u32, backend: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as MotionApi>::og_motion_set_backend(&Host, world, backend)
}

#[napi(js_name = "og_motion_presentation")]
pub fn og_motion_presentation(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as MotionApi>::og_motion_presentation(&Host, world, entity)
}

#[napi(js_name = "og_motion_poses")]
pub fn og_motion_poses(env: Env) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as MotionApi>::og_motion_poses(&Host)
}

#[napi(js_name = "og_destruction_damage")]
pub fn og_destruction_damage(env: Env, world: u32, entity: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as DestructionApi>::og_destruction_damage(&Host, world, entity, desc)
}

#[napi(js_name = "og_destruction_explode")]
pub fn og_destruction_explode(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as DestructionApi>::og_destruction_explode(&Host, world, desc)
}

#[napi(js_name = "og_destruction_fracture")]
pub fn og_destruction_fracture(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as DestructionApi>::og_destruction_fracture(&Host, world, entity)
}

#[napi(js_name = "og_destruction_info")]
pub fn og_destruction_info(env: Env, world: u32, entity: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as DestructionApi>::og_destruction_info(&Host, world, entity)
}

#[napi(js_name = "og_destruction_material")]
pub fn og_destruction_material(env: Env, world: u32, kind: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as DestructionApi>::og_destruction_material(&Host, world, kind)
}

#[napi(js_name = "og_destruction_capabilities")]
pub fn og_destruction_capabilities(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as DestructionApi>::og_destruction_capabilities(&Host, world)
}

#[napi(js_name = "og_destruction_carve2d")]
pub fn og_destruction_carve2d(env: Env, world: u32, entity: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as DestructionApi>::og_destruction_carve2d(&Host, world, entity, desc)
}

#[napi(js_name = "og_destruction_fill2d")]
pub fn og_destruction_fill2d(env: Env, world: u32, entity: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as DestructionApi>::og_destruction_fill2d(&Host, world, entity, desc)
}

#[napi(js_name = "og_destruction_explode2d")]
pub fn og_destruction_explode2d(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as DestructionApi>::og_destruction_explode2d(&Host, world, desc)
}

#[napi(js_name = "og_destruction_fracture2d")]
pub fn og_destruction_fracture2d(env: Env, world: u32, entity: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as DestructionApi>::og_destruction_fracture2d(&Host, world, entity, desc)
}

#[napi(js_name = "og_destruction_cell2d")]
pub fn og_destruction_cell2d(env: Env, world: u32, entity: f64, point: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as DestructionApi>::og_destruction_cell2d(&Host, world, entity, point)
}

#[napi(js_name = "og_vfx_spawn")]
pub fn og_vfx_spawn(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as VfxApi>::og_vfx_spawn(&Host, world, desc)
}

#[napi(js_name = "og_vfx_info")]
pub fn og_vfx_info(env: Env, world: u32, asset: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as VfxApi>::og_vfx_info(&Host, world, asset)
}

#[napi(js_name = "og_sight_visible")]
pub fn og_sight_visible(env: Env, world: u32, team: u32, point: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SightApi>::og_sight_visible(&Host, world, team, point)
}

#[napi(js_name = "og_sight_explored")]
pub fn og_sight_explored(env: Env, world: u32, team: u32, point: crate::NodeBytes) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SightApi>::og_sight_explored(&Host, world, team, point)
}

#[napi(js_name = "og_sight_reveal")]
pub fn og_sight_reveal(env: Env, world: u32, team: u32, point: crate::NodeBytes, radius: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SightApi>::og_sight_reveal(&Host, world, team, point, radius)
}

#[napi(js_name = "og_sight_forget")]
pub fn og_sight_forget(env: Env, world: u32, team: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SightApi>::og_sight_forget(&Host, world, team)
}

#[napi(js_name = "og_flow_load")]
pub fn og_flow_load(env: Env, world: u32, dialogue: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_load(&Host, world, dialogue)
}

#[napi(js_name = "og_flow_start")]
pub fn og_flow_start(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_start(&Host, world, desc)
}

#[napi(js_name = "og_flow_current")]
pub fn og_flow_current(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_current(&Host, world)
}

#[napi(js_name = "og_flow_view")]
pub fn og_flow_view(env: Env, world: u32, flow: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_view(&Host, world, flow)
}

#[napi(js_name = "og_flow_choose")]
pub fn og_flow_choose(env: Env, world: u32, flow: f64, index: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_choose(&Host, world, flow, index)
}

#[napi(js_name = "og_flow_advance")]
pub fn og_flow_advance(env: Env, world: u32, flow: f64, outcome: Option<String>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_advance(&Host, world, flow, outcome)
}

#[napi(js_name = "og_flow_play")]
pub fn og_flow_play(env: Env, world: u32, flow: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_play(&Host, world, flow)
}

#[napi(js_name = "og_flow_pause")]
pub fn og_flow_pause(env: Env, world: u32, flow: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_pause(&Host, world, flow)
}

#[napi(js_name = "og_flow_set_speed")]
pub fn og_flow_set_speed(env: Env, world: u32, flow: f64, speed: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_set_speed(&Host, world, flow, speed)
}

#[napi(js_name = "og_flow_set_fit")]
pub fn og_flow_set_fit(env: Env, world: u32, flow: f64, fit: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_set_fit(&Host, world, flow, fit)
}

#[napi(js_name = "og_flow_seek")]
pub fn og_flow_seek(env: Env, world: u32, flow: f64, time: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_seek(&Host, world, flow, time)
}

#[napi(js_name = "og_flow_inspect")]
pub fn og_flow_inspect(env: Env, world: u32, flow: f64, hotspot: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_inspect(&Host, world, flow, hotspot)
}

#[napi(js_name = "og_flow_gesture")]
pub fn og_flow_gesture(env: Env, world: u32, flow: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_gesture(&Host, world, flow, desc)
}

#[napi(js_name = "og_flow_set_music")]
pub fn og_flow_set_music(env: Env, world: u32, flow: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_set_music(&Host, world, flow, desc)
}

#[napi(js_name = "og_flow_history")]
pub fn og_flow_history(env: Env, world: u32, flow: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_history(&Host, world, flow)
}

#[napi(js_name = "og_flow_checkpoint")]
pub fn og_flow_checkpoint(env: Env, world: u32, flow: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_checkpoint(&Host, world, flow)
}

#[napi(js_name = "og_flow_jump")]
pub fn og_flow_jump(env: Env, world: u32, flow: f64, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_jump(&Host, world, flow, desc)
}

#[napi(js_name = "og_flow_skip")]
pub fn og_flow_skip(env: Env, world: u32, flow: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_skip(&Host, world, flow)
}

#[napi(js_name = "og_flow_chart")]
pub fn og_flow_chart(env: Env, world: u32, dialogue: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_chart(&Host, world, dialogue)
}

#[napi(js_name = "og_flow_stop")]
pub fn og_flow_stop(env: Env, world: u32, flow: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as FlowApi>::og_flow_stop(&Host, world, flow)
}

#[napi(js_name = "og_scene_preload")]
pub fn og_scene_preload(env: Env, world: u32, scene: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SceneApi>::og_scene_preload(&Host, world, scene)
}

#[napi(js_name = "og_scene_progress")]
pub fn og_scene_progress(env: Env, world: u32, scene: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SceneApi>::og_scene_progress(&Host, world, scene)
}

#[napi(js_name = "og_scene_release")]
pub fn og_scene_release(env: Env, world: u32, scene: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SceneApi>::og_scene_release(&Host, world, scene)
}

#[napi(js_name = "og_scene_change")]
pub fn og_scene_change(env: Env, world: u32, scene: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SceneApi>::og_scene_change(&Host, world, scene)
}

#[napi(js_name = "og_scene_current")]
pub fn og_scene_current(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as SceneApi>::og_scene_current(&Host, world)
}

#[napi(js_name = "og_loading_stage")]
pub fn og_loading_stage(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadingApi>::og_loading_stage(&Host, world, desc)
}

#[napi(js_name = "og_loading_done")]
pub fn og_loading_done(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadingApi>::og_loading_done(&Host, world)
}

#[napi(js_name = "og_loading_idle")]
pub fn og_loading_idle(env: Env, world: u32) -> bool {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadingApi>::og_loading_idle(&Host, world)
}

#[napi(js_name = "og_loading_status")]
pub fn og_loading_status(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as LoadingApi>::og_loading_status(&Host, world)
}

#[napi(js_name = "og_play_candidates")]
pub fn og_play_candidates(env: Env, world: u32, desc: Option<crate::NodeBytes>) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as PlayApi>::og_play_candidates(&Host, world, desc)
}

#[napi(js_name = "og_table_load")]
pub fn og_table_load(env: Env, world: u32, path: String, schema: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TableApi>::og_table_load(&Host, world, path, schema)
}

#[napi(js_name = "og_table_replace")]
pub fn og_table_replace(env: Env, world: u32, path: String, data: crate::NodeBytes, schema: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TableApi>::og_table_replace(&Host, world, path, data, schema)
}

#[napi(js_name = "og_table_row")]
pub fn og_table_row(env: Env, world: u32, table: String, id: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TableApi>::og_table_row(&Host, world, table, id)
}

#[napi(js_name = "og_table_rows")]
pub fn og_table_rows(env: Env, world: u32, table: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TableApi>::og_table_rows(&Host, world, table)
}

#[napi(js_name = "og_table_get")]
pub fn og_table_get(env: Env, world: u32, row: f64, schema: String) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TableApi>::og_table_get(&Host, world, row, schema)
}

#[napi(js_name = "og_table_name")]
pub fn og_table_name(env: Env, world: u32, row: f64) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TableApi>::og_table_name(&Host, world, row)
}

#[napi(js_name = "og_table_missing")]
pub fn og_table_missing(env: Env, world: u32) -> crate::NodeBytes {
    let _env = crate::EnvScope::enter(&env);
    <Host as TableApi>::og_table_missing(&Host, world)
}
