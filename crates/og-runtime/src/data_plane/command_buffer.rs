//! Shared-memory `TickCommandBuffer` executor (`SHARED_BYTES[0x5100..0x40000)`)
//! and unified packed range validation.

use super::{frame_header, wire};
use crate::engine::{Engine, engine, running};
use crate::host::codec::{FieldLayout, Layout};
use crate::host::shared;
use og_api::shared_layout::{CMD_BUF_CAP, CMD_BUF_OFFSET, CmdHeader, CmdOpcode};
use og_core::{Error, ErrorCode, Result};

/// Validates numeric min/max bounds directly on packed component/resource bytes
/// for every field whose bit is set in `dirty_mask` (or all fields if `dirty_mask == u64::MAX`).
///
/// Unified validation shared by `og_world_insert`, `og_world_set`, and `og_engine_write_component`.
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

/// Summary of one `TickCommandBuffer` batch commit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BatchStats {
    pub executed: u32,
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
    if let Some(f) = running(eng.id) {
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
            CmdOpcode::UiPatchSlice => {
                crate::present::ui::apply_command_slice(eng, payload)?;
            }
        }
        stats.executed += 1;
        offset += stride;
    }

    if let Ok(w) = eng.world() {
        frame_header::bump_world_change_rev(w.change_tick_typed().0 as u32);
    }
    Ok(stats)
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
