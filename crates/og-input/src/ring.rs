//! The shell's input ring: the SharedArrayBuffer the main thread writes page
//! input into and the engine Worker drains once per frame (
//! written by `packages/engine/src/web/input.ts`, whose layout this module
//! decodes and must match).
//!
//! The buffer is `(2 + 256 × 16) × 4` = 16,392 bytes of little-endian `i32`
//! words:
//!
//! | words | what |
//! |---|---|
//! | 0 | write index: events ever written (monotonic; the writer's `Atomics.store` publishes a slot) |
//! | 1 | read index: events ever drained (monotonic; the reader stores it back) |
//! | 2 + 16·s … | slot `s = index % 256` |
//!
//! One slot is 16 words: `kind` (0 key, 1 pointer, 2 wheel, 3 gamepad),
//! `action` (0 press, 1 down, 2 up, 3 click, 4 move), `button` (0 none, 1
//! left, 2 middle, 3 right), the key's UTF-8 length (≤ 32), then `x`, `y`,
//! `deltaX`, `deltaY` as f32 bits, then 32 bytes of the key code (words
//! 8–15); a pointer slot carries its pointer id (0 to 4) in word 8 instead.
//! A gamepad slot is the pad's raw state ([`crate::RawPad`]): word 1 the
//! pad (bits 0–3), connected (bit 4), the [`crate::PadLayout`] index (bits
//! 5–7) and hat 0 (bits 8–11); words 2–5 its SDL GUID; bytes 24–47 the
//! raw buttons, 0 to 255 for 0 to 1; bytes 48–63 the raw axes, i16
//! little-endian for -1 to 1. A text slot (kind 4, an
//! engine extension) carries word 1 0 for committed text or 1 for an input
//! method's composition, word 2 1 when it continues the text of the slot
//! before it (a text longer than [`TEXT_BYTES`] is split between characters
//! over several slots, which [`drain`] joins), word 3 the UTF-8 length and
//! the text in words 4–15. An a11y slot (kind 5, an engine extension) is
//! laid out as a text slot, word 1 the action (0 focus, 1 activate, 2
//! increment, 3 decrement) and the control's path as the text; the page
//! never sends an `agent` request (the probe's), which the writer refuses. A pointer
//! slot carries the mouse's relative movement (`movementX`, `movementY`)
//! as f32 bits in words 9–10 (0 when none). A pointer lock slot (kind 6,
//! an engine extension) carries word 1 1 when the pointer is locked now,
//! 0 when it was released. A key or
//! pointer slot carries
//! the event's time in words 6–7 (an f64: the page's
//! `performance.timeOrigin + timeStamp`, ms; 0 unknown), which the Worker
//! turns into the event's `at` (IDL `KeyInput.at`) before it injects it;
//! [`decode_slot`] leaves it out. Unused words are 0. The writer refuses an event when
//! `write - read ≥ 256` (the ring is full; the event is dropped), so a
//! reader never sees an overwritten slot. Modifiers do not cross the ring.
//!
//! Indices are compared with wrapping `u32` arithmetic here; the TypeScript
//! writer indexes slots with `%` on an `i32`, which stays correct for the
//! first 2^31 events of a page.

use crate::event::{
    A11yAct, InjectedInput, KeyAction, MAX_GAMEPADS, Modifiers, PointerAction, PointerButton,
};

/// Header words (write index, read index).
pub const HEADER_WORDS: usize = 2;
/// Words per slot.
pub const SLOT_WORDS: usize = 16;
/// Slots in the ring.
pub const SLOTS: usize = 256;
/// Bytes of key code a slot holds.
pub const KEY_BYTES: usize = 32;
/// The ring's size in bytes.
pub const BYTE_LEN: usize = (HEADER_WORDS + SLOTS * SLOT_WORDS) * 4;
/// Bytes of text a text slot holds (words 4–15).
pub const TEXT_BYTES: usize = 48;
/// `kind` values, by index.
pub const KINDS: [&str; 7] = [
    "key",
    "pointer",
    "wheel",
    "gamepad",
    "text",
    "a11y",
    "pointerLock",
];
/// `action` values, by index.
pub const ACTIONS: [&str; 5] = ["press", "down", "up", "click", "move"];
/// `button` values, by index.
pub const BUTTONS: [&str; 4] = ["none", "left", "middle", "right"];

fn word(ring: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(ring[i * 4..i * 4 + 4].try_into().expect("4 bytes"))
}

fn set_word(ring: &mut [u8], i: usize, v: u32) {
    ring[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
}

/// What [`drain`] took from a ring.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drained {
    /// The decoded events, oldest first.
    pub events: Vec<InjectedInput>,
    /// Slots that did not decode, each with its index and the reason.
    pub skipped: Vec<String>,
    /// The new read index (the write index read at the start).
    pub read: u32,
}

/// One slot (64 bytes) as an event; the reason when its words name no event.
pub fn decode_slot(slot: &[u8]) -> Result<InjectedInput, String> {
    if slot.len() != SLOT_WORDS * 4 {
        return Err(format!(
            "a slot is {} bytes, got {}",
            SLOT_WORDS * 4,
            slot.len()
        ));
    }
    let w = |i: usize| word(slot, i);
    let f = |i: usize| f32::from_bits(w(i));
    if w(0) == 4 {
        let len = w(3) as usize;
        if len > TEXT_BYTES {
            return Err(format!("text length {}", w(3) as i32));
        }
        let text = std::str::from_utf8(&slot[16..16 + len])
            .map_err(|_| "text that is not UTF-8".to_owned())?;
        return match w(1) {
            0 | 1 => Ok(InjectedInput::Text {
                text: text.to_owned(),
                composing: w(1) == 1,
            }),
            a => Err(format!("text action {}", a as i32)),
        };
    }
    if w(0) == 3 {
        let pad = w(1) & 0xF;
        if pad as usize >= MAX_GAMEPADS {
            return Err(format!("pad {pad}"));
        }
        let layout = crate::PadLayout::from_index(w(1) >> 5 & 7)
            .ok_or_else(|| format!("pad layout {}", w(1) >> 5 & 7))?;
        let mut raw = crate::RawPad {
            pad,
            connected: w(1) >> 4 & 1 != 0,
            layout,
            hat: (w(1) >> 8 & 0xF) as u8,
            ..crate::RawPad::default()
        };
        raw.guid.copy_from_slice(&slot[8..24]);
        for (i, v) in raw.buttons.iter_mut().enumerate() {
            *v = f32::from(slot[24 + i]) / 255.0;
        }
        for (i, v) in raw.axes.iter_mut().enumerate() {
            let q = i16::from_le_bytes([slot[48 + 2 * i], slot[49 + 2 * i]]);
            *v = (f32::from(q) / 32767.0).max(-1.0);
        }
        return Ok(InjectedInput::Gamepad(raw));
    }
    if w(0) == 6 {
        return match w(1) {
            0 | 1 => Ok(InjectedInput::PointerLock { locked: w(1) == 1 }),
            v => Err(format!("pointer lock {}", v as i32)),
        };
    }
    if w(0) == 5 {
        let len = w(3) as usize;
        if len > TEXT_BYTES {
            return Err(format!("a11y path length {}", w(3) as i32));
        }
        let path = std::str::from_utf8(&slot[16..16 + len])
            .map_err(|_| "an a11y path that is not UTF-8".to_owned())?;
        let action =
            A11yAct::from_index(w(1)).ok_or_else(|| format!("a11y action {}", w(1) as i32))?;
        if action == A11yAct::Agent {
            return Err("an agent request is the probe's, never the page's".into());
        }
        return Ok(InjectedInput::A11y {
            action,
            path: path.to_owned(),
            name: String::new(),
            value: String::new(),
        });
    }
    let action = ACTIONS
        .get(w(1) as usize)
        .copied()
        .ok_or_else(|| format!("action {}", w(1) as i32))?;
    match w(0) {
        0 => {
            let len = w(3) as usize;
            if len == 0 || len > KEY_BYTES {
                return Err(format!("key length {}", w(3) as i32));
            }
            let key = std::str::from_utf8(&slot[32..32 + len])
                .map_err(|_| "a key code that is not UTF-8".to_owned())?;
            let action = match action {
                "press" => KeyAction::Press,
                "down" => KeyAction::Down,
                "up" => KeyAction::Up,
                other => return Err(format!("key action '{other}'")),
            };
            Ok(InjectedInput::Key {
                key: key.to_owned(),
                action,
                modifiers: Modifiers::default(),
                subtick_q15: 0,
            })
        }
        1 => {
            let action = match action {
                "click" => PointerAction::Click,
                "move" => PointerAction::Move,
                "down" => PointerAction::Down,
                "up" => PointerAction::Up,
                other => return Err(format!("pointer action '{other}'")),
            };
            let button =
                PointerButton::from_index(w(2)).ok_or_else(|| format!("button {}", w(2) as i32))?;
            let (x, y) = (f(4), f(5));
            if !x.is_finite() || !y.is_finite() {
                return Err("a non-finite pointer position".into());
            }
            let (movement_x, movement_y) = (f(9), f(10));
            if !movement_x.is_finite() || !movement_y.is_finite() {
                return Err("a non-finite pointer movement".into());
            }
            Ok(InjectedInput::Pointer {
                action,
                x,
                y,
                button,
                id: w(8),
                movement_x,
                movement_y,
                subtick_q15: 0,
            })
        }
        2 => {
            let (x, y, delta_x, delta_y) = (f(4), f(5), f(6), f(7));
            if ![x, y, delta_x, delta_y].iter().all(|v| v.is_finite()) {
                return Err("a non-finite wheel value".into());
            }
            Ok(InjectedInput::Wheel {
                x,
                y,
                delta_x,
                delta_y,
            })
        }
        k => Err(format!("kind {}", k as i32)),
    }
}

/// One event as a slot's 64 bytes, as `writeRing` writes it. The key code
/// is truncated to [`KEY_BYTES`] as the writer does.
pub fn encode_slot(event: &InjectedInput) -> [u8; SLOT_WORDS * 4] {
    let mut slot = [0u8; SLOT_WORDS * 4];
    let index =
        |table: &[&str], name: &str| table.iter().position(|n| *n == name).unwrap_or(0) as u32;
    if let Some((kind, action, text)) = text_slot(event) {
        let mut cut = text.len().min(TEXT_BYTES);
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        set_word(&mut slot, 0, kind);
        set_word(&mut slot, 1, action);
        set_word(&mut slot, 3, cut as u32);
        slot[16..16 + cut].copy_from_slice(&text.as_bytes()[..cut]);
        return slot;
    }
    let (kind, action, button, xy, delta) = match event {
        InjectedInput::Key { key, action, .. } => {
            let bytes = &key.as_bytes()[..key.len().min(KEY_BYTES)];
            set_word(&mut slot, 3, bytes.len() as u32);
            slot[32..32 + bytes.len()].copy_from_slice(bytes);
            let a = match action {
                KeyAction::Press => "press",
                KeyAction::Down => "down",
                KeyAction::Up => "up",
            };
            (0, index(&ACTIONS, a), 0, (0.0, 0.0), (0.0, 0.0))
        }
        InjectedInput::Pointer {
            action,
            x,
            y,
            button,
            id,
            movement_x,
            movement_y,
            ..
        } => {
            set_word(&mut slot, 8, *id);
            set_word(&mut slot, 9, movement_x.to_bits());
            set_word(&mut slot, 10, movement_y.to_bits());
            let a = match action {
                PointerAction::Click => "click",
                PointerAction::Move => "move",
                PointerAction::Down => "down",
                PointerAction::Up => "up",
            };
            (1, index(&ACTIONS, a), button.index(), (*x, *y), (0.0, 0.0))
        }
        InjectedInput::Wheel {
            x,
            y,
            delta_x,
            delta_y,
        } => (2, 0, 0, (*x, *y), (*delta_x, *delta_y)),
        InjectedInput::Gamepad(g) => {
            set_word(&mut slot, 0, 3);
            set_word(
                &mut slot,
                1,
                g.pad | u32::from(g.connected) << 4 | g.layout.index() << 5 | u32::from(g.hat) << 8,
            );
            slot[8..24].copy_from_slice(&g.guid);
            for (i, v) in g.buttons.iter().enumerate() {
                slot[24 + i] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
            for (i, v) in g.axes.iter().enumerate() {
                let q = (v.clamp(-1.0, 1.0) * 32767.0).round() as i16;
                slot[48 + 2 * i..50 + 2 * i].copy_from_slice(&q.to_le_bytes());
            }
            return slot;
        }
        InjectedInput::PointerLock { locked } => {
            set_word(&mut slot, 0, 6);
            set_word(&mut slot, 1, u32::from(*locked));
            return slot;
        }
        InjectedInput::Text { .. } | InjectedInput::A11y { .. } => unreachable!("encoded above"),
        InjectedInput::Intent { .. } => unreachable!("intents use the recorded input path"),
    };
    set_word(&mut slot, 0, kind);
    set_word(&mut slot, 1, action);
    set_word(&mut slot, 2, button);
    set_word(&mut slot, 4, xy.0.to_bits());
    set_word(&mut slot, 5, xy.1.to_bits());
    set_word(&mut slot, 6, delta.0.to_bits());
    set_word(&mut slot, 7, delta.1.to_bits());
    slot
}

/// A text-shaped slot's kind, action word and text: typed text (kind 4,
/// composing or not) and an a11y request (kind 5, its path).
fn text_slot(event: &InjectedInput) -> Option<(u32, u32, &str)> {
    match event {
        InjectedInput::Text { text, composing } => Some((4, u32::from(*composing), text)),
        InjectedInput::A11y { action, path, .. } => Some((5, action.index(), path)),
        _ => None,
    }
}

/// `event` with its text (or path) replaced by `piece`.
fn with_piece(event: &InjectedInput, piece: &str) -> InjectedInput {
    match event {
        InjectedInput::Text { composing, .. } => InjectedInput::Text {
            text: piece.to_owned(),
            composing: *composing,
        },
        InjectedInput::A11y { action, .. } => InjectedInput::A11y {
            action: *action,
            path: piece.to_owned(),
            name: String::new(),
            value: String::new(),
        },
        e => e.clone(),
    }
}

/// A new, empty ring (all zero).
pub fn new_ring() -> Vec<u8> {
    vec![0; BYTE_LEN]
}

/// Appends an event as the main thread's `writeRing` does; `false` when the
/// ring is full (the event is dropped) or `ring` is not [`BYTE_LEN`] long.
/// For native hosts and tests; the web shell writes from TypeScript.
pub fn write(ring: &mut [u8], event: &InjectedInput) -> bool {
    if ring.len() != BYTE_LEN
        || matches!(
            event,
            InjectedInput::Intent { .. }
                | InjectedInput::A11y {
                    action: A11yAct::Agent,
                    ..
                }
        )
    {
        return false;
    }
    // A text (or a path) longer than a slot takes several, the later ones
    // continuing it.
    let slots: Vec<[u8; SLOT_WORDS * 4]> = match text_slot(event) {
        Some((_, _, text)) => {
            let mut out = Vec::new();
            let mut rest = text;
            loop {
                let mut cut = rest.len().min(TEXT_BYTES);
                while !rest.is_char_boundary(cut) {
                    cut -= 1;
                }
                let (head, tail) = rest.split_at(cut);
                let mut slot = encode_slot(&with_piece(event, head));
                set_word(&mut slot, 2, u32::from(!out.is_empty()));
                out.push(slot);
                if tail.is_empty() {
                    break out;
                }
                rest = tail;
            }
        }
        None => vec![encode_slot(event)],
    };
    let (w, r) = (word(ring, 0), word(ring, 1));
    if w.wrapping_sub(r) as usize + slots.len() > SLOTS {
        return false;
    }
    for (k, slot) in slots.iter().enumerate() {
        let at = (HEADER_WORDS + (w.wrapping_add(k as u32) as usize % SLOTS) * SLOT_WORDS) * 4;
        ring[at..at + SLOT_WORDS * 4].copy_from_slice(slot);
    }
    set_word(ring, 0, w.wrapping_add(slots.len() as u32));
    true
}

/// Every event written since the last drain, oldest first, from a copy of
/// the ring's bytes (or the live buffer). Slots that do not decode are
/// skipped with a reason. A header claiming more than [`SLOTS`] unread
/// events (a corrupt or foreign buffer) drains only the newest [`SLOTS`]
/// and says so. The caller stores [`Drained::read`] into word 1.
pub fn drain(ring: &[u8]) -> Drained {
    let mut out = Drained::default();
    if ring.len() != BYTE_LEN {
        out.skipped
            .push(format!("the ring is {} bytes, not {BYTE_LEN}", ring.len()));
        return out;
    }
    let (w, mut r) = (word(ring, 0), word(ring, 1));
    let unread = w.wrapping_sub(r) as usize;
    if unread > SLOTS {
        out.skipped.push(format!(
            "the header claims {unread} unread events; the ring holds {SLOTS}, so the oldest were skipped"
        ));
        r = w.wrapping_sub(SLOTS as u32);
    }
    while r != w {
        let at = (HEADER_WORDS + (r as usize % SLOTS) * SLOT_WORDS) * 4;
        let slot = &ring[at..at + SLOT_WORDS * 4];
        match decode_slot(slot) {
            // A text slot that continues the one before joins it.
            Ok(InjectedInput::Text { text, composing })
                if word(slot, 2) == 1
                    && matches!(out.events.last(), Some(InjectedInput::Text { composing: c, .. }) if *c == composing) =>
            {
                if let Some(InjectedInput::Text { text: before, .. }) = out.events.last_mut() {
                    before.push_str(&text);
                }
            }
            // So does an a11y slot continuing a path.
            Ok(InjectedInput::A11y { action, path, .. })
                if word(slot, 2) == 1
                    && matches!(out.events.last(), Some(InjectedInput::A11y { action: a, .. }) if *a == action) =>
            {
                if let Some(InjectedInput::A11y { path: before, .. }) = out.events.last_mut() {
                    before.push_str(&path);
                }
            }
            Ok(event) => out.events.push(event),
            Err(reason) => out.skipped.push(format!("event {r}: {reason}")),
        }
        r = r.wrapping_add(1);
    }
    out.read = w;
    out
}

/// [`drain`] for a ring this code owns: drains it and stores the read index.
pub fn drain_mut(ring: &mut [u8]) -> Drained {
    let drained = drain(ring);
    if ring.len() == BYTE_LEN {
        set_word(ring, 1, drained.read);
    }
    drained
}

/// Decodes a packed sequence of 64-byte slots extracted from the input ring,
/// returning each decoded event paired with its page timestamp in ms (0.0 when
/// absent or not a key/pointer event). Continuation slots for `Text` and `A11y`
/// are joined identically to [`drain`].
pub fn decode_slots_timed(slots: &[u8]) -> Vec<(InjectedInput, f64)> {
    const SLOT_BYTES: usize = SLOT_WORDS * 4;
    let count = slots.len() / SLOT_BYTES;
    let mut out: Vec<(InjectedInput, f64)> = Vec::with_capacity(count);
    for i in 0..count {
        let slot = &slots[i * SLOT_BYTES..(i + 1) * SLOT_BYTES];
        let time_ms = match word(slot, 0) {
            0 | 1 => f64::from_le_bytes(slot[24..32].try_into().expect("8 bytes")),
            _ => 0.0,
        };
        match decode_slot(slot) {
            Ok(InjectedInput::Text { text, composing })
                if word(slot, 2) == 1
                    && matches!(out.last(), Some((InjectedInput::Text { composing: c, .. }, _)) if *c == composing) =>
            {
                if let Some((InjectedInput::Text { text: before, .. }, _)) = out.last_mut() {
                    before.push_str(&text);
                }
            }
            Ok(InjectedInput::A11y { action, path, .. })
                if word(slot, 2) == 1
                    && matches!(out.last(), Some((InjectedInput::A11y { action: a, .. }, _)) if *a == action) =>
            {
                if let Some((InjectedInput::A11y { path: before, .. }, _)) = out.last_mut() {
                    before.push_str(&path);
                }
            }
            Ok(event) => out.push((event, time_ms)),
            Err(_) => {}
        }
    }
    out
}
