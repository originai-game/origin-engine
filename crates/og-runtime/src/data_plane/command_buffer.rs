//! Shared-memory 12-opcode `TickCommandBuffer` executor (`SHARED_BYTES[0x5100..0x40000)`),
//! deterministic `EntityPreAllocPool` (`[0x0100..0x1100)`), and unified packed range validation.

use super::{frame_header, wire};
use crate::engine::{Engine, before_structural, engine, queued_structural, running};
use crate::host::codec::{FieldLayout, Layout, RecordKind};
use crate::host::shared;
use og_api::shared_layout::{
    CMD_BUF_CAP, CMD_BUF_OFFSET, CmdHeader, CmdOpcode, ENTITY_POOL_CAP, ENTITY_POOL_OFFSET,
};
use og_api::wire::positional::PosReader;
use og_core::{Error, ErrorCode, Result};
use og_ecs::{Entity, SchemaId};

/// Validates numeric min/max bounds directly on packed component/resource bytes
/// for every field whose bit is set in `dirty_mask` (or all fields if `dirty_mask == u64::MAX`).
///
/// Unified validation shared by `og_world_insert`, `og_world_set`,
/// `og_engine_write_component`, and `TickCommandBuffer` opcodes `0x0001..0x0003`.
pub fn validate_packed_ranges(layout: &Layout, bytes: &[u8], dirty_mask: u64) -> Result<()> {
    let mut at = 0usize;
    for (idx, field) in layout.fields.iter().enumerate() {
        let size = field.ty.size();
        let end = at.saturating_add(size);
        if end > bytes.len() {
            return Err(Error::with_code(
                ErrorCode::SchemaMismatch,
                format!(
                    "'{}': packed byte length {} shorter than field '{}' end {end}",
                    layout.schema,
                    bytes.len(),
                    field.name
                ),
            )
            .with_component(&layout.schema));
        }
        let check = idx >= 64 || ((dirty_mask >> idx) & 1) != 0;
        if check && (field.min.is_some() || field.max.is_some()) {
            validate_field_bytes(&layout.schema, field, &bytes[at..end])?;
        }
        at = end;
    }
    Ok(())
}

fn validate_field_bytes(schema: &str, f: &FieldLayout, raw: &[u8]) -> Result<()> {
    use og_core::reflect::FieldType;
    let check_num = |n: f64| -> Result<()> {
        if let Some(min) = f.min.filter(|min| n < *min) {
            return Err(Error::with_code(
                ErrorCode::RangeViolation,
                format!("'{schema}.{}': {n} is below the minimum {min}", f.name),
            )
            .with_component(schema));
        }
        if let Some(max) = f.max.filter(|max| n > *max) {
            return Err(Error::with_code(
                ErrorCode::RangeViolation,
                format!("'{schema}.{}': {n} is above the maximum {max}", f.name),
            )
            .with_component(schema));
        }
        Ok(())
    };
    match f.ty {
        FieldType::F32 => check_num(f64::from(f32::from_le_bytes(raw[..4].try_into().unwrap()))),
        FieldType::F64 => check_num(f64::from_le_bytes(raw[..8].try_into().unwrap())),
        FieldType::I32 => check_num(f64::from(i32::from_le_bytes(raw[..4].try_into().unwrap()))),
        FieldType::U32 => check_num(f64::from(u32::from_le_bytes(raw[..4].try_into().unwrap()))),
        FieldType::Vec2 => {
            for &c in raw.as_chunks::<4>().0.iter().take(2) {
                check_num(f64::from(f32::from_le_bytes(c)))?;
            }
            Ok(())
        }
        FieldType::Vec3 => {
            for &c in raw.as_chunks::<4>().0.iter().take(3) {
                check_num(f64::from(f32::from_le_bytes(c)))?;
            }
            Ok(())
        }
        FieldType::Vec4 | FieldType::Quat => {
            for &c in raw.as_chunks::<4>().0.iter().take(4) {
                check_num(f64::from(f32::from_le_bytes(c)))?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Applies masked packed field bytes from `src` into `dst` (both full-record-sized buffers)
/// for every field bit set in `dirty_mask`.
pub fn apply_masked_fields(
    layout: &Layout,
    dst: &mut [u8],
    src: &[u8],
    dirty_mask: u64,
) -> Result<()> {
    let mut at = 0usize;
    for (idx, field) in layout.fields.iter().enumerate() {
        let size = field.ty.size();
        let end = at + size;
        if end > dst.len() || end > src.len() {
            return Err(Error::with_code(
                ErrorCode::SchemaMismatch,
                format!(
                    "'{}': masked write size mismatch at field '{}'",
                    layout.schema, field.name
                ),
            )
            .with_component(&layout.schema));
        }
        if idx < 64 && ((dirty_mask >> idx) & 1) != 0 {
            dst[at..end].copy_from_slice(&src[at..end]);
        }
        at = end;
    }
    Ok(())
}

/// Publishes pre-allocated deterministic entity IDs into `SHARED_BYTES[ENTITY_POOL_OFFSET..]`.
pub fn publish_entity_pool(ids: &[u64]) {
    let count = ids.len().min(ENTITY_POOL_CAP);
    shared::with(|buf| {
        for (i, &id) in ids[..count].iter().enumerate() {
            let at = ENTITY_POOL_OFFSET + i * 8;
            buf[at..at + 8].copy_from_slice(&id.to_le_bytes());
        }
    });
    frame_header::update(|h| {
        h.entity_pool_head = 0;
        h.entity_pool_len = count as u32;
    });
}

/// Drains unconsumed pre-allocated entity IDs in exact reverse order for deterministic return.
pub fn take_unused_entity_pool() -> Vec<u64> {
    let h = frame_header::read();
    let head = (h.entity_pool_head as usize).min(ENTITY_POOL_CAP);
    let len = (h.entity_pool_len as usize).min(ENTITY_POOL_CAP);
    if head >= len {
        frame_header::update(|hdr| {
            hdr.entity_pool_head = 0;
            hdr.entity_pool_len = 0;
        });
        return Vec::new();
    }
    let unused = shared::with(|buf| {
        let mut out = Vec::with_capacity(len - head);
        for i in head..len {
            let at = ENTITY_POOL_OFFSET + i * 8;
            out.push(u64::from_le_bytes(buf[at..at + 8].try_into().unwrap()));
        }
        out
    });
    frame_header::update(|hdr| {
        hdr.entity_pool_head = 0;
        hdr.entity_pool_len = 0;
    });
    unused
}

/// Summary of one `TickCommandBuffer` batch commit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BatchStats {
    pub executed: u32,
    pub structural: bool,
}

/// Flushes and executes all pending commands in `SHARED_BYTES[CMD_BUF_OFFSET..]` for `world`.
/// Returns `0` on success or `-(ErrorCode as i32)` after writing the structured error to scratch.
pub fn og_engine_flush_commands(world: u32) -> i32 {
    match flush_commands_inner(world) {
        Ok(_) => 0,
        Err(e) => {
            wire::write_error(&e);
            -(e.code() as i32)
        }
    }
}

/// Executes all queued commands currently residing in `SHARED_BYTES[CMD_BUF_OFFSET..]`.
pub fn flush_commands_inner(world: u32) -> Result<BatchStats> {
    let header = frame_header::read();
    let write_pos = (header.cmd_write_pos as usize).min(CMD_BUF_CAP);
    let count = header.cmd_count;
    if write_pos == 0 || count == 0 {
        return Ok(BatchStats::default());
    }
    // Copy the command slice out before mutating the world (which may touch SCRATCH).
    let packet = shared::with(|buf| buf[CMD_BUF_OFFSET..CMD_BUF_OFFSET + write_pos].to_vec());
    frame_header::update(|h| {
        h.cmd_write_pos = 0;
        h.cmd_count = 0;
    });

    let eng = engine(world).map_err(|m| Error::with_code(ErrorCode::InvalidArgument, m))?;
    execute_packet(&eng, &packet, count)
}

/// Parses and executes a copied 8B-aligned command packet against `eng`.
pub(crate) fn execute_packet(
    eng: &Engine,
    packet: &[u8],
    expected_count: u32,
) -> Result<BatchStats> {
    let mut offset = 0usize;
    let mut stats = BatchStats::default();
    let mut despawn_batch: Vec<(Entity, bool)> = Vec::new();
    let in_sys = running(eng.id);
    if let Some(f) = in_sys {
        let st = eng.state.borrow();
        if let Some(sys) = st.systems.get(f.system)
            && !sys.commands
        {
            return Err(Error::with_code(
                ErrorCode::AccessDenied,
                format!(
                    "system '{}' declared `commands: false` and may not queue structural commands",
                    sys.name
                ),
            )
            .with_system(&sys.name));
        }
    }

    while offset + 8 <= packet.len() && stats.executed < expected_count {
        let opcode_raw = u16::from_le_bytes([packet[offset], packet[offset + 1]]);
        let _flags = u16::from_le_bytes([packet[offset + 2], packet[offset + 3]]);
        let payload_len = u32::from_le_bytes([
            packet[offset + 4],
            packet[offset + 5],
            packet[offset + 6],
            packet[offset + 7],
        ]);
        let stride = CmdHeader::aligned_stride(payload_len);
        let payload_start = offset + 8;
        let payload_end = payload_start + payload_len as usize;
        if payload_end > packet.len() || offset + stride > packet.len() {
            return Err(Error::with_code(
                ErrorCode::ParseFailed,
                format!("TickCommandBuffer truncated at offset {offset} (len {payload_len})"),
            ));
        }
        let payload = &packet[payload_start..payload_end];
        let opcode = CmdOpcode::from_u16(opcode_raw).ok_or_else(|| {
            Error::with_code(
                ErrorCode::ParseFailed,
                format!("unknown TickCommandBuffer opcode 0x{opcode_raw:04x}"),
            )
        })?;

        match opcode {
            CmdOpcode::Spawn => {
                stats.structural = true;
                exec_spawn(eng, in_sys, payload)?;
            }
            CmdOpcode::InsertComp => {
                stats.structural = true;
                exec_insert_comp(eng, in_sys, payload)?;
            }
            CmdOpcode::SetCompMask => {
                exec_set_comp_mask(eng, in_sys, payload)?;
            }
            CmdOpcode::RemoveComp => {
                stats.structural = true;
                exec_remove_comp(eng, in_sys, payload)?;
            }
            CmdOpcode::Despawn => {
                stats.structural = true;
                let mut r = PosReader::new(payload);
                let e = Entity::from_bits(r.read_u64()?);
                let recursive = r.read_u32()? != 0;
                despawn_batch.push((e, recursive));
            }
            CmdOpcode::EmitEvent => {
                exec_emit_event(eng, in_sys, payload)?;
            }
            CmdOpcode::SetResourceMask => {
                exec_set_resource_mask(eng, in_sys, payload)?;
            }
            CmdOpcode::TagOp => {
                exec_tag_op(eng, in_sys, payload)?;
            }
            CmdOpcode::UiPatchSlice => {
                crate::present::ui::apply_command_slice(eng, payload)?;
            }
            CmdOpcode::AudioOp | CmdOpcode::RenderImmediate | CmdOpcode::PhysicsOp => {
                // Domain-specific sub-op slices are forwarded to their domain queues in Wave 2.2/2.3;
                // validating alignment & length guarantees forward-clean binary framing.
                let mut r = PosReader::new(payload);
                let _sub_or_len = r.read_u32()?;
            }
        }
        stats.executed += 1;
        offset += stride;
    }

    if !despawn_batch.is_empty() {
        exec_despawn_batch(eng, in_sys, &despawn_batch)?;
    }

    if let Ok(w) = eng.world() {
        frame_header::bump_world_change_rev(w.change_tick_typed().0 as u32);
    }
    Ok(stats)
}

fn layout_by_schema_id(eng: &Engine, schema_id: u32) -> Result<(Layout, SchemaId)> {
    let st = eng.state.borrow();
    let name = st.names_by_id.get(schema_id as usize).ok_or_else(|| {
        Error::with_code(
            ErrorCode::NotFound,
            format!("no registered schema id {schema_id}"),
        )
    })?;
    let layout =
        st.layouts.get(name).cloned().ok_or_else(|| {
            Error::with_code(ErrorCode::NotFound, format!("no layout for '{name}'"))
        })?;
    Ok((layout, SchemaId::from_index(schema_id)))
}

fn exec_spawn(eng: &Engine, in_sys: Option<&crate::engine::Frame>, payload: &[u8]) -> Result<()> {
    let mut r = PosReader::new(payload);
    let _pre_entity_bits = r.read_u64()?;
    let comp_count = r.read_u16()? as usize;
    let name_len = r.read_u16()? as usize;
    let name = if name_len > 0 {
        let mut bytes = Vec::with_capacity(name_len);
        for _ in 0..name_len {
            bytes.push(r.read_u8()?);
        }
        String::from_utf8(bytes).map_err(|e| {
            Error::with_code(
                ErrorCode::ParseFailed,
                format!("invalid entity name UTF-8: {e}"),
            )
        })?
    } else {
        String::new()
    };
    let mut comps = Vec::with_capacity(comp_count);
    for _ in 0..comp_count {
        let schema_idx = r.read_u32()?;
        let data = r.read_bytes()?;
        let (layout, id) = layout_by_schema_id(eng, schema_idx)?;
        validate_packed_ranges(&layout, data, u64::MAX)?;
        comps.push((id, data.to_vec()));
    }
    if let Some(f) = in_sys {
        queued_structural();
        // SAFETY: `in_sys` is published only while the active system is on the stack.
        let ctx = unsafe { f.ctx() };
        let e = ctx.spawn_bytes(comps)?;
        if !name.is_empty() {
            ctx.set_name(e, &name);
        }
        return Ok(());
    }
    before_structural(eng);
    let mut w = eng
        .world()
        .map_err(|m| Error::with_code(ErrorCode::AccessDenied, m))?;
    let e = w.spawn_bytes(comps)?;
    if !name.is_empty() {
        let _ = w.set_name(e, &name);
    }
    Ok(())
}

fn exec_insert_comp(
    eng: &Engine,
    in_sys: Option<&crate::engine::Frame>,
    payload: &[u8],
) -> Result<()> {
    let mut r = PosReader::new(payload);
    let e = Entity::from_bits(r.read_u64()?);
    let schema_idx = r.read_u32()?;
    let data = r.read_bytes()?;
    let (layout, id) = layout_by_schema_id(eng, schema_idx)?;
    validate_packed_ranges(&layout, data, u64::MAX)?;
    if let Some(f) = in_sys {
        queued_structural();
        // SAFETY: `in_sys` is published only while the active system is on the stack.
        return unsafe { f.ctx() }.insert_bytes(e, id, data);
    }
    before_structural(eng);
    let mut w = eng
        .world()
        .map_err(|m| Error::with_code(ErrorCode::AccessDenied, m))?;
    w.insert_bytes(e, id, data)
}

fn exec_set_comp_mask(
    eng: &Engine,
    in_sys: Option<&crate::engine::Frame>,
    payload: &[u8],
) -> Result<()> {
    let mut r = PosReader::new(payload);
    let e = Entity::from_bits(r.read_u64()?);
    let schema_idx = r.read_u32()?;
    let mask = r.read_u64()?;
    let src = r.read_bytes()?;
    let (layout, id) = layout_by_schema_id(eng, schema_idx)?;
    if let Some(f) = in_sys {
        // SAFETY: `in_sys` is published only while the active system is on the stack.
        let ctx = unsafe { f.ctx() };
        let mut current = ctx.get_bytes(e, id)?;
        apply_masked_fields(&layout, &mut current, src, mask)?;
        validate_packed_ranges(&layout, &current, mask)?;
        return ctx.set_bytes(e, id, &current);
    }
    // In-place overwrite: NEVER triggers `before_structural`, keeping column views alive!
    let w = eng
        .world()
        .map_err(|m| Error::with_code(ErrorCode::AccessDenied, m))?;
    let mut current = w.get_bytes(e, id)?;
    apply_masked_fields(&layout, &mut current, src, mask)?;
    validate_packed_ranges(&layout, &current, mask)?;
    w.set_bytes(e, id, &current)
}

fn exec_remove_comp(
    eng: &Engine,
    in_sys: Option<&crate::engine::Frame>,
    payload: &[u8],
) -> Result<()> {
    let mut r = PosReader::new(payload);
    let e = Entity::from_bits(r.read_u64()?);
    let schema_idx = r.read_u32()?;
    let (_, id) = layout_by_schema_id(eng, schema_idx)?;
    if let Some(f) = in_sys {
        queued_structural();
        // SAFETY: `in_sys` is published only while the active system is on the stack.
        return unsafe { f.ctx() }.remove_id(e, id);
    }
    before_structural(eng);
    let mut w = eng
        .world()
        .map_err(|m| Error::with_code(ErrorCode::AccessDenied, m))?;
    w.remove_id(e, id)
}

fn exec_despawn_batch(
    eng: &Engine,
    in_sys: Option<&crate::engine::Frame>,
    batch: &[(Entity, bool)],
) -> Result<()> {
    if let Some(f) = in_sys {
        queued_structural();
        // SAFETY: `in_sys` is published only while the active system is on the stack.
        let ctx = unsafe { f.ctx() };
        for &(e, recursive) in batch {
            if recursive {
                ctx.defer(move |w| {
                    let _ = w.despawn_recursive(e)?;
                    Ok(())
                });
            } else {
                ctx.despawn(e)?;
            }
        }
        return Ok(());
    }
    before_structural(eng);
    let mut w = eng
        .world()
        .map_err(|m| Error::with_code(ErrorCode::AccessDenied, m))?;
    for &(e, recursive) in batch {
        if !w.is_alive(e) {
            continue;
        }
        if recursive {
            let _ = w.despawn_recursive(e)?;
        } else {
            w.despawn(e)?;
        }
    }
    Ok(())
}

fn exec_emit_event(
    eng: &Engine,
    in_sys: Option<&crate::engine::Frame>,
    payload: &[u8],
) -> Result<()> {
    let mut r = PosReader::new(payload);
    let schema_idx = r.read_u32()?;
    let data = r.read_bytes()?;
    let (layout, id) = layout_by_schema_id(eng, schema_idx)?;
    if layout.kind != RecordKind::Event {
        return Err(Error::with_code(
            ErrorCode::InvalidArgument,
            format!("'{}' is not an event", layout.schema),
        ));
    }
    validate_packed_ranges(&layout, data, u64::MAX)?;
    if let Some(f) = in_sys {
        // SAFETY: `in_sys` is published only while the active system is on the stack.
        return unsafe { f.ctx() }.send_bytes(id, data);
    }
    let mut w = eng
        .world()
        .map_err(|m| Error::with_code(ErrorCode::AccessDenied, m))?;
    w.send_bytes(id, data)
}

fn exec_set_resource_mask(
    eng: &Engine,
    in_sys: Option<&crate::engine::Frame>,
    payload: &[u8],
) -> Result<()> {
    let mut r = PosReader::new(payload);
    let schema_idx = r.read_u32()?;
    let _pad = r.read_u32()?;
    let mask = r.read_u64()?;
    let src = r.read_bytes()?;
    let (layout, id) = layout_by_schema_id(eng, schema_idx)?;
    if let Some(f) = in_sys {
        // SAFETY: `in_sys` is published only while the active system is on the stack.
        let ctx = unsafe { f.ctx() };
        let mut current = ctx.resource_bytes(id)?;
        apply_masked_fields(&layout, &mut current, src, mask)?;
        validate_packed_ranges(&layout, &current, mask)?;
        return ctx.set_resource_bytes(id, &current);
    }
    let mut w = eng
        .world()
        .map_err(|m| Error::with_code(ErrorCode::AccessDenied, m))?;
    let mut current = w.resource_bytes(id)?;
    apply_masked_fields(&layout, &mut current, src, mask)?;
    validate_packed_ranges(&layout, &current, mask)?;
    w.insert_resource_bytes(id, &current)
}

fn exec_tag_op(eng: &Engine, in_sys: Option<&crate::engine::Frame>, payload: &[u8]) -> Result<()> {
    let mut r = PosReader::new(payload);
    let e = Entity::from_bits(r.read_u64()?);
    let tag_id = SchemaId::from_index(r.read_u32()?);
    let set = r.read_u32()? != 0;
    if let Some(f) = in_sys {
        // SAFETY: `in_sys` is published only while the active system is on the stack.
        let ctx = unsafe { f.ctx() };
        ctx.defer(move |w| {
            if set {
                let _ = w.add_tag(e, tag_id)?;
            } else {
                let _ = w.remove_tag(e, tag_id)?;
            }
            Ok(())
        });
        return Ok(());
    }
    let mut w = eng
        .world()
        .map_err(|m| Error::with_code(ErrorCode::AccessDenied, m))?;
    if set {
        let _ = w.add_tag(e, tag_id)?;
    } else {
        let _ = w.remove_tag(e, tag_id)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::codec::{Layout, RecordKind};
    use og_core::reflect::{FieldDecl, FieldType, Schema};

    const fn f32_decl(name: &'static str) -> FieldDecl {
        FieldDecl {
            name,
            ty: FieldType::F32,
            doc: "",
            label: None,
            unit: None,
            worldspace: None,
            min: None,
            max: None,
            tunable: false,
            default: None,
            variants: &[],
        }
    }

    #[test]
    fn apply_masked_fields_respects_declaration_order() {
        let schema = Schema::declared(
            "TestComp",
            "",
            &[f32_decl("zeta"), f32_decl("alpha"), f32_decl("beta")],
        );
        let layout = Layout::from_schema(&schema, RecordKind::Component);
        let mut dst = Vec::new();
        dst.extend_from_slice(&1.0f32.to_le_bytes());
        dst.extend_from_slice(&2.0f32.to_le_bytes());
        dst.extend_from_slice(&3.0f32.to_le_bytes());

        let mut src = Vec::new();
        src.extend_from_slice(&10.0f32.to_le_bytes());
        src.extend_from_slice(&99.0f32.to_le_bytes());
        src.extend_from_slice(&30.0f32.to_le_bytes());

        // Set only bit 2 (`beta` in declaration order), leaving bits 0 (`zeta`) and 1 (`alpha`) unset.
        apply_masked_fields(&layout, &mut dst, &src, 1 << 2).unwrap();

        let z = f32::from_le_bytes(dst[0..4].try_into().unwrap());
        let a = f32::from_le_bytes(dst[4..8].try_into().unwrap());
        let b = f32::from_le_bytes(dst[8..12].try_into().unwrap());
        assert_eq!(z, 1.0, "unset bit 0 must stay untouched");
        assert_eq!(a, 2.0, "unset bit 1 must stay untouched");
        assert_eq!(b, 30.0, "set bit 2 must update");
    }
}
