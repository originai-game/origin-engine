//! Compact binary `UiOpV2` codec for `CMD_UI_PATCH_SLICE (0x000B)` in
//! `TickCommandBuffer` (RFC-04 §3.2).
//!
//! Layout:
//! - `[op_count: u32 (LE)]`
//! - Followed by `op_count` variable-length records, each prefixed by a 1-byte
//!   opcode (`0x01..=0x12`), little-endian scalars, and length-prefixed UTF-8
//!   strings (`u32` byte length + bytes).
//!
//! Scalar transforms (`Opacity`, `ScaleX`, `ScaleY`, `TranslateX`, `TranslateY`,
//! `RotateRad`) decode directly into `f32` without string formatting or parsing,
//! feeding `DirectXf` -> `retable()` with zero allocations and zero relayout.

use og_api::wire::{
    UiCreateOp, UiEventKind, UiHostTag, UiInsertOp, UiListenOp, UiNodeOp, UiOp, UiPointsOp,
    UiPropOp, UiRect, UiRefreshOp, UiRemoveOp, UiStringsOp, UiTextOp, UiViewBoxOp,
};

/// Typed scalar property IDs for `UiOpV2::SetScalar` (`0x07`).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScalarProp {
    Opacity = 0,
    ScaleX = 1,
    ScaleY = 2,
    TranslateX = 3,
    TranslateY = 4,
    RotateRad = 5,
    Wipe = 6,
    Hold = 7,
    StrokeWidth = 8,
    ScrollToX = 9,
    ScrollToY = 10,
    Delay = 11,
}

impl ScalarProp {
    pub fn from_u8(v: u8) -> Option<Self> {
        Some(match v {
            0 => Self::Opacity,
            1 => Self::ScaleX,
            2 => Self::ScaleY,
            3 => Self::TranslateX,
            4 => Self::TranslateY,
            5 => Self::RotateRad,
            6 => Self::Wipe,
            7 => Self::Hold,
            8 => Self::StrokeWidth,
            9 => Self::ScrollToX,
            10 => Self::ScrollToY,
            11 => Self::Delay,
            _ => return None,
        })
    }
}

/// Typed boolean property IDs for `UiOpV2::SetBool` (`0x08`).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoolProp {
    Disabled = 0,
    Selected = 1,
    Checked = 2,
    Expanded = 3,
    Busy = 4,
    Invalid = 5,
    Trap = 6,
    Modal = 7,
    Focus = 8,
    Scrollbar = 9,
    Occlusion = 10,
    Clamp = 11,
    Edge = 12,
    Restart = 13,
}

impl BoolProp {
    pub fn from_u8(v: u8) -> Option<Self> {
        Some(match v {
            0 => Self::Disabled,
            1 => Self::Selected,
            2 => Self::Checked,
            3 => Self::Expanded,
            4 => Self::Busy,
            5 => Self::Invalid,
            6 => Self::Trap,
            7 => Self::Modal,
            8 => Self::Focus,
            9 => Self::Scrollbar,
            10 => Self::Occlusion,
            11 => Self::Clamp,
            12 => Self::Edge,
            13 => Self::Restart,
            _ => return None,
        })
    }

    pub fn prop_name(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Selected => "selected",
            Self::Checked => "checked",
            Self::Expanded => "expanded",
            Self::Busy => "busy",
            Self::Invalid => "invalid",
            Self::Trap => "trap",
            Self::Modal => "modal",
            Self::Focus => "focus",
            Self::Scrollbar => "scrollbar",
            Self::Occlusion => "occlusion",
            Self::Clamp => "clamp",
            Self::Edge => "edge",
            Self::Restart => "restart",
        }
    }
}

/// Binary retained UI mutation op (`UiOpV2`).
#[derive(Clone, Debug, PartialEq)]
pub enum UiOpV2 {
    Create {
        id: u32,
        tag: UiHostTag,
    },
    CreateText {
        id: u32,
        text: String,
    },
    SetText {
        id: u32,
        text: String,
    },
    SetClass {
        id: u32,
        text: String,
    },
    SetStyle {
        id: u32,
        text: String,
    },
    SetContentClass {
        id: u32,
        text: String,
    },
    SetScalar {
        id: u32,
        prop: ScalarProp,
        value: f32,
    },
    SetBool {
        id: u32,
        prop: BoolProp,
        value: bool,
    },
    SetProp {
        id: u32,
        name: String,
        value: String,
    },
    Listen {
        id: u32,
        event: UiEventKind,
        on: bool,
    },
    Insert {
        parent: u32,
        child: u32,
        before: u32,
    },
    Remove {
        parent: u32,
        child: u32,
    },
    Release {
        id: u32,
    },
    Placeholder {
        id: u32,
    },
    Strings {
        id: String,
    },
    Refresh {
        begin: bool,
    },
    SetPoints {
        id: u32,
        points: Vec<[f32; 2]>,
    },
    SetViewBox {
        id: u32,
        bounds: Option<[f32; 4]>,
    },
}

fn tag_to_u8(t: UiHostTag) -> u8 {
    match t {
        UiHostTag::View => 0,
        UiHostTag::Text => 1,
        UiHostTag::Image => 2,
        UiHostTag::Scroll => 3,
        UiHostTag::Input => 4,
        UiHostTag::Icon => 5,
        UiHostTag::Line => 6,
        UiHostTag::Effect => 7,
    }
}

fn tag_from_u8(v: u8) -> Result<UiHostTag, String> {
    Ok(match v {
        0 => UiHostTag::View,
        1 => UiHostTag::Text,
        2 => UiHostTag::Image,
        3 => UiHostTag::Scroll,
        4 => UiHostTag::Input,
        5 => UiHostTag::Icon,
        6 => UiHostTag::Line,
        7 => UiHostTag::Effect,
        _ => return Err(format!("invalid UiOpV2 host tag {v}")),
    })
}

fn event_to_u8(e: UiEventKind) -> u8 {
    match e {
        UiEventKind::Press => 0,
        UiEventKind::Tap => 1,
        UiEventKind::PointerDown => 2,
        UiEventKind::PointerMove => 3,
        UiEventKind::PointerEnter => 4,
        UiEventKind::PointerLeave => 5,
        UiEventKind::PointerUp => 6,
        UiEventKind::Wheel => 7,
        UiEventKind::Focus => 8,
        UiEventKind::Blur => 9,
        UiEventKind::Key => 10,
        UiEventKind::Change => 11,
        UiEventKind::Action => 12,
        UiEventKind::LongPress => 13,
        UiEventKind::Hold => 14,
        UiEventKind::DragStart => 15,
        UiEventKind::DragMove => 16,
        UiEventKind::DragEnd => 17,
        UiEventKind::Drop => 18,
        UiEventKind::Pinch => 19,
        UiEventKind::Rotate => 20,
        UiEventKind::Swipe => 21,
        UiEventKind::ContextMenu => 22,
        UiEventKind::Scroll => 23,
        UiEventKind::Agent => 24,
        UiEventKind::Layout => 25,
        UiEventKind::Arrive => 26,
        UiEventKind::Cue => 27,
    }
}

fn event_from_u8(v: u8) -> Result<UiEventKind, String> {
    Ok(match v {
        0 => UiEventKind::Press,
        1 => UiEventKind::Tap,
        2 => UiEventKind::PointerDown,
        3 => UiEventKind::PointerMove,
        4 => UiEventKind::PointerEnter,
        5 => UiEventKind::PointerLeave,
        6 => UiEventKind::PointerUp,
        7 => UiEventKind::Wheel,
        8 => UiEventKind::Focus,
        9 => UiEventKind::Blur,
        10 => UiEventKind::Key,
        11 => UiEventKind::Change,
        12 => UiEventKind::Action,
        13 => UiEventKind::LongPress,
        14 => UiEventKind::Hold,
        15 => UiEventKind::DragStart,
        16 => UiEventKind::DragMove,
        17 => UiEventKind::DragEnd,
        18 => UiEventKind::Drop,
        19 => UiEventKind::Pinch,
        20 => UiEventKind::Rotate,
        21 => UiEventKind::Swipe,
        22 => UiEventKind::ContextMenu,
        23 => UiEventKind::Scroll,
        24 => UiEventKind::Agent,
        25 => UiEventKind::Layout,
        26 => UiEventKind::Arrive,
        27 => UiEventKind::Cue,
        _ => return Err(format!("invalid UiOpV2 event kind {v}")),
    })
}

/// Encodes a slice of [`UiOpV2`] mutations into compact little-endian bytes.
pub fn encode_v2_ops(ops: &[UiOpV2]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + ops.len() * 12);
    out.extend_from_slice(&(ops.len() as u32).to_le_bytes());
    let push_str = |buf: &mut Vec<u8>, s: &str| {
        buf.extend_from_slice(&(s.len() as u32).to_le_bytes());
        buf.extend_from_slice(s.as_bytes());
    };
    for op in ops {
        match op {
            UiOpV2::Create { id, tag } => {
                out.push(0x01);
                out.extend_from_slice(&id.to_le_bytes());
                out.push(tag_to_u8(*tag));
            }
            UiOpV2::CreateText { id, text } => {
                out.push(0x02);
                out.extend_from_slice(&id.to_le_bytes());
                push_str(&mut out, text);
            }
            UiOpV2::SetText { id, text } => {
                out.push(0x03);
                out.extend_from_slice(&id.to_le_bytes());
                push_str(&mut out, text);
            }
            UiOpV2::SetClass { id, text } => {
                out.push(0x04);
                out.extend_from_slice(&id.to_le_bytes());
                push_str(&mut out, text);
            }
            UiOpV2::SetStyle { id, text } => {
                out.push(0x05);
                out.extend_from_slice(&id.to_le_bytes());
                push_str(&mut out, text);
            }
            UiOpV2::SetContentClass { id, text } => {
                out.push(0x06);
                out.extend_from_slice(&id.to_le_bytes());
                push_str(&mut out, text);
            }
            UiOpV2::SetScalar { id, prop, value } => {
                out.push(0x07);
                out.extend_from_slice(&id.to_le_bytes());
                out.push(*prop as u8);
                out.extend_from_slice(&value.to_le_bytes());
            }
            UiOpV2::SetBool { id, prop, value } => {
                out.push(0x08);
                out.extend_from_slice(&id.to_le_bytes());
                out.push(*prop as u8);
                out.push(u8::from(*value));
            }
            UiOpV2::SetProp { id, name, value } => {
                out.push(0x09);
                out.extend_from_slice(&id.to_le_bytes());
                push_str(&mut out, name);
                push_str(&mut out, value);
            }
            UiOpV2::Listen { id, event, on } => {
                out.push(0x0A);
                out.extend_from_slice(&id.to_le_bytes());
                out.push(event_to_u8(*event));
                out.push(u8::from(*on));
            }
            UiOpV2::Insert {
                parent,
                child,
                before,
            } => {
                out.push(0x0B);
                out.extend_from_slice(&parent.to_le_bytes());
                out.extend_from_slice(&child.to_le_bytes());
                out.extend_from_slice(&before.to_le_bytes());
            }
            UiOpV2::Remove { parent, child } => {
                out.push(0x0C);
                out.extend_from_slice(&parent.to_le_bytes());
                out.extend_from_slice(&child.to_le_bytes());
            }
            UiOpV2::Release { id } => {
                out.push(0x0D);
                out.extend_from_slice(&id.to_le_bytes());
            }
            UiOpV2::Placeholder { id } => {
                out.push(0x0E);
                out.extend_from_slice(&id.to_le_bytes());
            }
            UiOpV2::Strings { id } => {
                out.push(0x0F);
                push_str(&mut out, id);
            }
            UiOpV2::Refresh { begin } => {
                out.push(0x10);
                out.push(u8::from(*begin));
            }
            UiOpV2::SetPoints { id, points } => {
                out.push(0x11);
                out.extend_from_slice(&id.to_le_bytes());
                out.extend_from_slice(&(points.len() as u32).to_le_bytes());
                for &[x, y] in points {
                    out.extend_from_slice(&x.to_le_bytes());
                    out.extend_from_slice(&y.to_le_bytes());
                }
            }
            UiOpV2::SetViewBox { id, bounds } => {
                out.push(0x12);
                out.extend_from_slice(&id.to_le_bytes());
                match bounds {
                    Some([x, y, w, h]) => {
                        out.push(1);
                        out.extend_from_slice(&x.to_le_bytes());
                        out.extend_from_slice(&y.to_le_bytes());
                        out.extend_from_slice(&w.to_le_bytes());
                        out.extend_from_slice(&h.to_le_bytes());
                    }
                    None => out.push(0),
                }
            }
        }
    }
    out
}

/// Decodes a binary `CMD_UI_PATCH_SLICE` payload into [`UiOpV2`] operations.
pub fn decode_v2_ops(bytes: &[u8]) -> Result<Vec<UiOpV2>, String> {
    let mut pos = 0usize;
    let take = |pos: &mut usize, n: usize| -> Result<&[u8], String> {
        let end = pos
            .checked_add(n)
            .ok_or_else(|| "UiOpV2 slice overflow".to_owned())?;
        let s = bytes
            .get(*pos..end)
            .ok_or_else(|| "truncated UiOpV2 slice".to_owned())?;
        *pos = end;
        Ok(s)
    };
    let read_u8 = |pos: &mut usize| -> Result<u8, String> { Ok(take(pos, 1)?[0]) };
    let read_u32 = |pos: &mut usize| -> Result<u32, String> {
        let b: [u8; 4] = take(pos, 4)?.try_into().unwrap();
        Ok(u32::from_le_bytes(b))
    };
    let read_f32 = |pos: &mut usize| -> Result<f32, String> {
        let b: [u8; 4] = take(pos, 4)?.try_into().unwrap();
        Ok(f32::from_le_bytes(b))
    };
    let read_str = |pos: &mut usize| -> Result<String, String> {
        let len = read_u32(pos)? as usize;
        let s = take(pos, len)?;
        std::str::from_utf8(s)
            .map(str::to_owned)
            .map_err(|e| format!("invalid UTF-8 in UiOpV2: {e}"))
    };

    let count = read_u32(&mut pos)? as usize;
    let mut ops = Vec::with_capacity(count.min(4096));
    for _ in 0..count {
        let tag = read_u8(&mut pos)?;
        let op = match tag {
            0x01 => UiOpV2::Create {
                id: read_u32(&mut pos)?,
                tag: tag_from_u8(read_u8(&mut pos)?)?,
            },
            0x02 => UiOpV2::CreateText {
                id: read_u32(&mut pos)?,
                text: read_str(&mut pos)?,
            },
            0x03 => UiOpV2::SetText {
                id: read_u32(&mut pos)?,
                text: read_str(&mut pos)?,
            },
            0x04 => UiOpV2::SetClass {
                id: read_u32(&mut pos)?,
                text: read_str(&mut pos)?,
            },
            0x05 => UiOpV2::SetStyle {
                id: read_u32(&mut pos)?,
                text: read_str(&mut pos)?,
            },
            0x06 => UiOpV2::SetContentClass {
                id: read_u32(&mut pos)?,
                text: read_str(&mut pos)?,
            },
            0x07 => {
                let id = read_u32(&mut pos)?;
                let prop_raw = read_u8(&mut pos)?;
                let prop = ScalarProp::from_u8(prop_raw)
                    .ok_or_else(|| format!("invalid UiOpV2 scalar prop {prop_raw}"))?;
                let value = read_f32(&mut pos)?;
                UiOpV2::SetScalar { id, prop, value }
            }
            0x08 => {
                let id = read_u32(&mut pos)?;
                let prop_raw = read_u8(&mut pos)?;
                let prop = BoolProp::from_u8(prop_raw)
                    .ok_or_else(|| format!("invalid UiOpV2 bool prop {prop_raw}"))?;
                let value = read_u8(&mut pos)? != 0;
                UiOpV2::SetBool { id, prop, value }
            }
            0x09 => UiOpV2::SetProp {
                id: read_u32(&mut pos)?,
                name: read_str(&mut pos)?,
                value: read_str(&mut pos)?,
            },
            0x0A => UiOpV2::Listen {
                id: read_u32(&mut pos)?,
                event: event_from_u8(read_u8(&mut pos)?)?,
                on: read_u8(&mut pos)? != 0,
            },
            0x0B => UiOpV2::Insert {
                parent: read_u32(&mut pos)?,
                child: read_u32(&mut pos)?,
                before: read_u32(&mut pos)?,
            },
            0x0C => UiOpV2::Remove {
                parent: read_u32(&mut pos)?,
                child: read_u32(&mut pos)?,
            },
            0x0D => UiOpV2::Release {
                id: read_u32(&mut pos)?,
            },
            0x0E => UiOpV2::Placeholder {
                id: read_u32(&mut pos)?,
            },
            0x0F => UiOpV2::Strings {
                id: read_str(&mut pos)?,
            },
            0x10 => UiOpV2::Refresh {
                begin: read_u8(&mut pos)? != 0,
            },
            0x11 => {
                let id = read_u32(&mut pos)?;
                let n = read_u32(&mut pos)? as usize;
                let mut points = Vec::with_capacity(n.min(4096));
                for _ in 0..n {
                    points.push([read_f32(&mut pos)?, read_f32(&mut pos)?]);
                }
                UiOpV2::SetPoints { id, points }
            }
            0x12 => {
                let id = read_u32(&mut pos)?;
                let bounds = match read_u8(&mut pos)? {
                    0 => None,
                    1 => Some([
                        read_f32(&mut pos)?,
                        read_f32(&mut pos)?,
                        read_f32(&mut pos)?,
                        read_f32(&mut pos)?,
                    ]),
                    t => return Err(format!("invalid UiOpV2 viewBox tag {t}")),
                };
                UiOpV2::SetViewBox { id, bounds }
            }
            other => return Err(format!("unknown UiOpV2 opcode 0x{other:02x}")),
        };
        ops.push(op);
    }
    Ok(ops)
}

/// Converts a non-fast-path [`UiOpV2`] into its canonical [`UiOp`] representation.
pub fn to_wire_op(op: UiOpV2) -> UiOp {
    match op {
        UiOpV2::Create { id, tag } => UiOp::Create(UiCreateOp { id, tag }),
        UiOpV2::CreateText { id, text } => UiOp::CreateText(UiTextOp { id, text }),
        UiOpV2::SetText { id, text } => UiOp::SetText(UiTextOp { id, text }),
        UiOpV2::SetClass { id, text } => UiOp::SetClass(UiTextOp { id, text }),
        UiOpV2::SetStyle { id, text } => UiOp::SetStyle(UiTextOp { id, text }),
        UiOpV2::SetContentClass { id, text } => UiOp::SetProp(UiPropOp {
            id,
            name: "contentClass".into(),
            value: text,
        }),
        UiOpV2::SetScalar { id, prop, value } => {
            let name = match prop {
                ScalarProp::Opacity => "directOpacity",
                ScalarProp::ScaleX => "scaleX",
                ScalarProp::ScaleY => "scaleY",
                ScalarProp::TranslateX => "translateX",
                ScalarProp::TranslateY => "translateY",
                ScalarProp::RotateRad => "rotateRad",
                ScalarProp::Wipe => "wipe",
                ScalarProp::Hold => "hold",
                ScalarProp::StrokeWidth => "strokeWidth",
                ScalarProp::ScrollToX => "scrollToX",
                ScalarProp::ScrollToY => "scrollToY",
                ScalarProp::Delay => "delay",
            };
            UiOp::SetProp(UiPropOp {
                id,
                name: name.into(),
                value: format!("{value}"),
            })
        }
        UiOpV2::SetBool { id, prop, value } => UiOp::SetProp(UiPropOp {
            id,
            name: prop.prop_name().into(),
            value: if value { "true".into() } else { String::new() },
        }),
        UiOpV2::SetProp { id, name, value } => UiOp::SetProp(UiPropOp { id, name, value }),
        UiOpV2::Listen { id, event, on } => UiOp::Listen(UiListenOp { id, event, on }),
        UiOpV2::Insert {
            parent,
            child,
            before,
        } => UiOp::Insert(UiInsertOp {
            parent,
            child,
            before,
        }),
        UiOpV2::Remove { parent, child } => UiOp::Remove(UiRemoveOp { parent, child }),
        UiOpV2::Release { id } => UiOp::Release(UiNodeOp { id }),
        UiOpV2::Placeholder { id } => UiOp::Placeholder(UiNodeOp { id }),
        UiOpV2::Strings { id } => UiOp::Strings(UiStringsOp { id }),
        UiOpV2::Refresh { begin } => UiOp::Refresh(UiRefreshOp { begin }),
        UiOpV2::SetPoints { id, points } => UiOp::SetPoints(UiPointsOp {
            id,
            points: points
                .into_iter()
                .map(|[x, y]| og_core::math::Vec2::new(x, y))
                .collect(),
        }),
        UiOpV2::SetViewBox { id, bounds } => UiOp::SetViewBox(UiViewBoxOp {
            id,
            bounds: bounds.map(|[x, y, width, height]| UiRect {
                x,
                y,
                width,
                height,
            }),
        }),
    }
}
