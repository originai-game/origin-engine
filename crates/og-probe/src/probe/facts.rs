//! Read-only Seam 5 fact primitives, `query` cursor pagination, `capture_strip`,
//! and `wait_until` on [`Probe`].
//!
//! Entire module is compiled out under `--features publish`.

#![cfg(not(feature = "publish"))]

use super::*;
use crate::protocol::{
    CaptureStripParams, CaptureStripResult, ClearanceParams, ClearanceResult, DebugView,
    EcsDiffParams, EcsDiffResult, EcsQueryParams, EcsQueryResult, EntityRow, FrameTelemetry,
    FrameTelemetryParams, OverlapParams, ProjectParams, ProjectedPoint, RaycastHit, RaycastParams,
    StripTile, TableGetParams, TableGetResult, TablePatchParams, TablePatchResult, TablesResult,
    TraceEventsParams, TraceEventsResult, UiFactsParams, UnprojectParams, UnprojectResult,
    WaitCondition, WaitUntilParams, WaitUntilResult, WorldSemanticsParams,
};

/// Default page size for `query`.
const DEFAULT_QUERY_LIMIT: usize = 64;
/// Maximum page size for `query`.
const MAX_QUERY_LIMIT: usize = 1024;
/// Maximum frames in a single `capture_strip` call.
const MAX_STRIP_FRAMES: u32 = 64;

pub(super) struct StripJob {
    params: CaptureStripParams,
    waiting_at: u64,
    frames: Vec<(u64, crate::frame::Rgba)>,
}

impl Probe {
    /// Paginated, filtered ECS query.
    ///
    /// Entities are sorted deterministically by `(index, generation)` and paginated
    /// using an exclusive cursor (`entity.to_bits()`).
    pub fn query(&self, world: &World, params: &EcsQueryParams) -> EcsQueryResult {
        let limit = params
            .limit
            .map(|n| n as usize)
            .unwrap_or(DEFAULT_QUERY_LIMIT)
            .clamp(1, MAX_QUERY_LIMIT);

        let with_ids: Option<Vec<SchemaId>> = params
            .with
            .iter()
            .map(|name| world.id_by_name(name).ok())
            .collect();
        let Some(with_ids) = with_ids else {
            return EcsQueryResult {
                tick: world.time().tick,
                total_matched: 0,
                next_cursor: None,
                rows: Vec::new(),
            };
        };
        let without_ids: Vec<SchemaId> = params
            .without
            .iter()
            .filter_map(|name| world.id_by_name(name).ok())
            .collect();
        let transform_id = params
            .near
            .as_ref()
            .and_then(|_| engine_type(world, "Transform").ok());

        let mut entities: Vec<Entity> = world.entities();
        entities.sort_by_key(|e| (e.index(), e.generation()));

        let mut matched: Vec<(Entity, String)> = Vec::new();
        for e in entities {
            let id_str = self.names.id_of(world, e);
            if !params.ids.is_empty() && !matches_any_id(&id_str, &params.ids) {
                continue;
            }
            if !with_ids.iter().all(|&cid| world.get_bytes(e, cid).is_ok()) {
                continue;
            }
            if without_ids
                .iter()
                .any(|&cid| world.get_bytes(e, cid).is_ok())
            {
                continue;
            }
            if let Some(near) = &params.near {
                let Some(tid) = transform_id else {
                    continue;
                };
                let Some(pos) = entity_position(world, e, tid) else {
                    continue;
                };
                let dx = pos[0] - near.point[0];
                let dy = pos[1] - near.point[1];
                let dz = pos[2] - near.point[2];
                if dx * dx + dy * dy + dz * dz > near.radius * near.radius {
                    continue;
                }
            }
            matched.push((e, id_str));
        }

        let total_matched = matched.len() as u64;
        let start_idx = match params.cursor {
            Some(cursor_bits) => {
                let cursor_e = Entity::from_bits(cursor_bits);
                let key = (cursor_e.index(), cursor_e.generation());
                matched
                    .iter()
                    .position(|(e, _)| (e.index(), e.generation()) > key)
                    .unwrap_or(matched.len())
            }
            None => 0,
        };

        let page = &matched[start_idx..];
        let take = page.len().min(limit);
        let next_cursor = if page.len() > take {
            page.get(take.saturating_sub(1)).map(|(e, _)| e.to_bits())
        } else {
            None
        };

        let mut rows = Vec::with_capacity(take);
        for (e, id_str) in &page[..take] {
            let components = build_entity_components(world, *e, &params.fields);
            rows.push(EntityRow {
                id: id_str.clone(),
                components,
            });
        }

        EcsQueryResult {
            tick: world.time().tick,
            total_matched,
            next_cursor,
            rows,
        }
    }

    /// Incremental ECS diff since `since_tick`.
    pub fn diff(&self, world: &World, params: &EcsDiffParams) -> Result<EcsDiffResult, String> {
        self.host
            .seam5
            .as_ref()
            .ok_or_else(|| "this host has no ECS diff tracker".to_string())?
            .diff(world, params)
    }

    /// Queries the causal ECS event ring buffer.
    pub fn trace_events(
        &self,
        world: &World,
        params: &TraceEventsParams,
    ) -> Result<TraceEventsResult, String> {
        self.host
            .seam5
            .as_ref()
            .ok_or_else(|| "this host has no trace_events ring".to_string())?
            .trace_events(world, params)
    }

    /// Projects world-space 3D points through the active (or named) camera.
    pub fn project(
        &self,
        world: &World,
        params: &ProjectParams,
    ) -> Result<Vec<ProjectedPoint>, String> {
        self.host
            .seam5
            .as_ref()
            .ok_or_else(|| "this host has no camera projection provider".to_string())?
            .project(world, params)
    }

    /// Unprojects a screen pixel coordinate into a world-space ray.
    pub fn unproject(
        &self,
        world: &World,
        params: &UnprojectParams,
    ) -> Result<UnprojectResult, String> {
        self.host
            .seam5
            .as_ref()
            .ok_or_else(|| "this host has no camera projection provider".to_string())?
            .unproject(world, params)
    }

    /// Read-only physics raycast over the authoritative BVH.
    pub fn raycast(
        &self,
        world: &World,
        params: &RaycastParams,
    ) -> Result<Vec<RaycastHit>, String> {
        self.host
            .seam5
            .as_ref()
            .ok_or_else(|| "this host has no physics raycast provider".to_string())?
            .raycast(world, params)
    }

    /// Read-only physics shape overlap over the authoritative BVH.
    pub fn overlap(&self, world: &World, params: &OverlapParams) -> Result<Vec<String>, String> {
        self.host
            .seam5
            .as_ref()
            .ok_or_else(|| "this host has no physics overlap provider".to_string())?
            .overlap(world, params)
    }

    /// Ground clearance, collider-vs-visual-mesh delta, and penetrating contacts.
    pub fn clearance(
        &self,
        world: &World,
        params: &ClearanceParams,
    ) -> Result<ClearanceResult, String> {
        self.host
            .seam5
            .as_ref()
            .ok_or_else(|| "this host has no physics clearance provider".to_string())?
            .clearance(world, params)
    }

    /// Real-time UI facts (`UiFacts`).
    pub fn ui_facts(&self, world: &World, params: &UiFactsParams) -> Result<Value, String> {
        self.host
            .seam5
            .as_ref()
            .ok_or_else(|| "this host has no ui_facts provider".to_string())?
            .ui_facts(world, params)
    }

    /// Pure factual frame luminance and rendering telemetry (`FrameTelemetry`).
    pub fn frame_telemetry(
        &self,
        world: &World,
        params: &FrameTelemetryParams,
    ) -> Result<FrameTelemetry, String> {
        self.host
            .seam5
            .as_ref()
            .ok_or_else(|| "this host has no frame_telemetry provider".to_string())?
            .frame_telemetry(world, params)
    }

    /// Persisted terrain semantics (towns, roads, bridges, POIs, caves, biomes).
    pub fn world_semantics(
        &self,
        world: &World,
        params: &WorldSemanticsParams,
    ) -> Result<Value, String> {
        self.host
            .seam5
            .as_ref()
            .ok_or_else(|| "this host has no world_semantics provider".to_string())?
            .world_semantics(world, params)
    }

    /// List loaded runtime data tables with their reflected field schemas.
    pub fn tables(&self, world: &World) -> Result<TablesResult, String> {
        self.host
            .table_probe
            .as_ref()
            .ok_or_else(|| "this host has no table provider".to_string())?
            .tables(world)
    }

    /// Read one row or paginated rows from a loaded runtime data table.
    pub fn table_get(
        &self,
        world: &World,
        params: &TableGetParams,
    ) -> Result<TableGetResult, String> {
        self.host
            .table_probe
            .as_ref()
            .ok_or_else(|| "this host has no table provider".to_string())?
            .table_get(world, params)
    }

    /// Patch fields of one row in memory (never mutates source files; rolled back by restore).
    pub fn table_patch(
        &self,
        world: &World,
        params: &TablePatchParams,
    ) -> Result<TablePatchResult, String> {
        self.host
            .table_probe
            .as_ref()
            .ok_or_else(|| "this host has no table provider".to_string())?
            .table_patch(world, params)
    }

    /// Captures `count` frames spaced `every_ticks` apart and composites them
    /// into a single tick-stamped PNG contact sheet.
    pub fn capture_strip(
        &mut self,
        world: &mut World,
        params: &CaptureStripParams,
    ) -> og_core::Result<Option<CaptureStripResult>> {
        if !self.host.has_renderer() {
            return Ok(None);
        }
        let count = params.count.clamp(1, MAX_STRIP_FRAMES);
        let every = u64::from(params.every_ticks);
        if every.saturating_mul(u64::from(count.saturating_sub(1))) > PLAYTEST_MAX_TICKS {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("capture_strip exceeds PLAYTEST_MAX_TICKS ({PLAYTEST_MAX_TICKS})"),
            ));
        }
        let width = params.width.unwrap_or(0).min(MAX_CAPTURE_EDGE);
        let height = params.height.unwrap_or(0).min(MAX_CAPTURE_EDGE);
        let debug_view: DebugView = params.debug_view;

        // A deferred readback resumes at the current tile. Only a completed
        // tile may advance the simulation to the next sample.
        let mut frames = match self.saves.strip.take() {
            Some(job) if job.params == *params && job.waiting_at == world.time().tick => job.frames,
            _ => Vec::with_capacity(count as usize),
        };
        loop {
            let captured = self
                .host
                .capture
                .as_mut()
                .and_then(|c| c.capture_with_debug(world, width, height, debug_view));
            let Some(frame) = captured else {
                if self.host.capture.as_ref().is_some_and(|c| c.deferred()) {
                    self.saves.strip = Some(StripJob {
                        params: params.clone(),
                        waiting_at: world.time().tick,
                        frames,
                    });
                }
                return Ok(None);
            };
            let rgba = crate::frame::decode_png(&frame.png)
                .map_err(|e| Error::new(ErrorKind::Invalid, format!("capture_strip: {e}")))?;
            frames.push((world.time().tick, rgba));
            if frames.len() == count as usize {
                break;
            }
            if every > 0 {
                self.advance(world, every)?;
            }
        }

        let tile_w = frames.iter().map(|(_, r)| r.width).max().unwrap_or(1);
        let tile_h = frames.iter().map(|(_, r)| r.height).max().unwrap_or(1);
        let cols = params
            .cols
            .unwrap_or_else(|| (count as f32).sqrt().ceil() as u32)
            .clamp(1, count);
        let rows = count.div_ceil(cols);
        let sheet_w = tile_w.saturating_mul(cols).max(1);
        let sheet_h = tile_h.saturating_mul(rows).max(1);
        let mut sheet = crate::frame::Rgba::filled(sheet_w, sheet_h, [12, 12, 14, 255]);
        let mut tiles = Vec::with_capacity(frames.len());

        for (idx, (tick, tile)) in frames.into_iter().enumerate() {
            let col = (idx as u32) % cols;
            let row = (idx as u32) / cols;
            let ox = col * tile_w;
            let oy = row * tile_h;
            blit_rgba(&mut sheet, &tile, ox, oy);
            stamp_tick_badge(&mut sheet, ox + 4, oy + 4, tick);
            tiles.push(StripTile {
                index: idx as u32,
                tick,
                rect: [ox, oy, tile.width, tile.height],
            });
        }

        let png_bytes = sheet.png();
        let out_path = match output_path(params.out.as_ref()) {
            Ok(p) => p,
            Err(msg) => return Err(Error::new(ErrorKind::Invalid, msg)),
        };
        if let Some(ref p) = out_path {
            let tick = world.time().tick;
            self.out.emit(
                world.time().elapsed(),
                Output {
                    tick,
                    action: "capture_strip".into(),
                    path: Some(p.clone()),
                    payload: Payload::Png {
                        width: sheet.width,
                        height: sheet.height,
                        bytes: png_bytes.clone(),
                    },
                },
            );
        }

        Ok(Some(CaptureStripResult {
            width: sheet.width,
            height: sheet.height,
            png: base64::encode(&png_bytes),
            sheet: out_path,
            tiles,
        }))
    }

    /// Deterministically advances up to `max_ticks` until `condition` matches.
    pub fn wait_until(
        &mut self,
        world: &mut World,
        params: &WaitUntilParams,
    ) -> og_core::Result<WaitUntilResult> {
        let start_tick = world.time().tick;
        let max_ticks = u64::from(params.max_ticks).min(PLAYTEST_MAX_TICKS);
        let step = u64::from(params.step.unwrap_or(1).max(1));
        let mut advanced = 0u64;

        loop {
            if let Some(evidence) =
                self.check_wait_condition(world, start_tick, &params.condition)?
            {
                return Ok(WaitUntilResult {
                    matched: true,
                    tick: world.time().tick,
                    ticks_advanced: advanced as u32,
                    evidence,
                });
            }
            if advanced >= max_ticks || self.clock.quit {
                return Ok(WaitUntilResult {
                    matched: false,
                    tick: world.time().tick,
                    ticks_advanced: advanced as u32,
                    evidence: Value::Null,
                });
            }
            let delta = step.min(max_ticks - advanced);
            let before = world.time().tick;
            self.advance(world, delta)?;
            let moved = world.time().tick.saturating_sub(before);
            advanced += moved;
            if moved == 0 {
                return Ok(WaitUntilResult {
                    matched: false,
                    tick: world.time().tick,
                    ticks_advanced: advanced as u32,
                    evidence: Value::Null,
                });
            }
        }
    }

    fn check_wait_condition(
        &mut self,
        world: &mut World,
        start_tick: u64,
        condition: &WaitCondition,
    ) -> og_core::Result<Option<Value>> {
        match condition {
            WaitCondition::Expect { expect } => {
                let prev_quiet = self.checks.quiet;
                self.checks.quiet = true;
                let res = self.expect(world, expect);
                self.checks.quiet = prev_quiet;
                match res {
                    Ok(r) if r.status == crate::expect::Status::Pass => Ok(Some(r.to_json())),
                    Ok(_) => Ok(None),
                    Err(msg) => Err(Error::new(ErrorKind::Invalid, msg)),
                }
            }
            WaitCondition::Event {
                event,
                entity,
                field_eq,
            } => {
                let traced = self
                    .trace_events(
                        world,
                        &TraceEventsParams {
                            since_tick: Some(start_tick),
                            types: Some(vec![event.clone()]),
                            entity: entity.clone(),
                            limit: Some(128),
                            clear: Some(false),
                        },
                    )
                    .map_err(|msg| Error::new(ErrorKind::Invalid, msg))?;
                for entry in traced.events {
                    let fields_match = match field_eq {
                        None => true,
                        Some(req) => req
                            .iter()
                            .all(|(k, v)| entry.payload.get(k).is_some_and(|got| got == v)),
                    };
                    if fields_match {
                        return Ok(Some(serde_json::to_value(&entry).unwrap_or(Value::Null)));
                    }
                }
                Ok(None)
            }
        }
    }
}

fn matches_any_id(id: &str, filters: &[String]) -> bool {
    filters.iter().any(|pattern| {
        if let Some(prefix) = pattern.strip_suffix('*') {
            id.starts_with(prefix)
        } else {
            id == pattern
        }
    })
}

fn entity_position(world: &World, e: Entity, transform_id: SchemaId) -> Option<[f32; 3]> {
    let schema = world.schema(transform_id).ok()?;
    let bytes = world.get_bytes(e, transform_id).ok()?;
    let idx = schema.field_index("position")?;
    let layout = Layout::of(schema);
    let field = &schema.fields[idx];
    let v = value::field_json(field.ty, &bytes[layout.range(idx)]);
    let x = v.get("x").and_then(Value::as_f64)? as f32;
    let y = v.get("y").and_then(Value::as_f64)? as f32;
    let z = v.get("z").and_then(Value::as_f64).unwrap_or(0.0) as f32;
    Some([x, y, z])
}

fn build_entity_components(world: &World, e: Entity, fields: &[String]) -> Map<String, Value> {
    let mut out = Map::new();
    for (schema, bytes) in Probe::components(world, e) {
        if fields.is_empty() {
            out.insert(
                schema.name.clone(),
                Value::Object(value::component_json(&schema, &bytes)),
            );
            continue;
        }
        let whole = fields.iter().any(|f| f == &schema.name);
        if whole {
            out.insert(
                schema.name.clone(),
                Value::Object(value::component_json(&schema, &bytes)),
            );
            continue;
        }
        let prefix = format!("{}.", schema.name);
        let wanted: Vec<&str> = fields
            .iter()
            .filter_map(|f| f.strip_prefix(&prefix))
            .collect();
        if wanted.is_empty() {
            continue;
        }
        let full = value::component_json(&schema, &bytes);
        let mut projected = Map::new();
        for key in wanted {
            if let Some(v) = full.get(key) {
                projected.insert(key.to_owned(), v.clone());
            }
        }
        if !projected.is_empty() {
            out.insert(schema.name.clone(), Value::Object(projected));
        }
    }
    out
}

fn blit_rgba(dst: &mut crate::frame::Rgba, src: &crate::frame::Rgba, ox: u32, oy: u32) {
    for y in 0..src.height {
        let dy = oy + y;
        if dy >= dst.height {
            break;
        }
        let copy_w = src.width.min(dst.width.saturating_sub(ox)) as usize;
        let src_start = (y as usize * src.width as usize) * 4;
        let dst_start = (dy as usize * dst.width as usize + ox as usize) * 4;
        dst.pixels[dst_start..dst_start + copy_w * 4]
            .copy_from_slice(&src.pixels[src_start..src_start + copy_w * 4]);
    }
}

fn stamp_tick_badge(dst: &mut crate::frame::Rgba, x: u32, y: u32, tick: u64) {
    let text = tick.to_string();
    let scale = 2u32;
    let w = (text.len() as u32) * 4 * scale + 6;
    let h = 5 * scale + 6;
    dst.fill(
        i64::from(x),
        i64::from(y),
        i64::from(w),
        i64::from(h),
        [16, 16, 20, 220],
    );
    dst.digits(
        i64::from(x) + 3,
        i64::from(y) + 3,
        &text,
        scale,
        [240, 240, 245, 255],
    );
}
