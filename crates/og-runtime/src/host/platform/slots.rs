//! Save slots (saveSlot, loadSlot): a save split into parts under a manifest, written and read back as a chain of store calls.

use super::*;

/// The longest slot name: room for a part's suffix (`.b7`) in a key.
pub(super) const MAX_SLOT_NAME: usize = 60;

/// The most parts a slot's text takes, and so the longest text: 8 of a
/// key's 64 KiB, 512 KiB, so a slot's two banks fit the platform's 1 MiB
/// a player and game (a 5,000-entity world, half of it physics bodies,
/// saves to about 437 KiB; past that, a selection keeps what the game
/// needs in a few KiB).
pub(super) const MAX_PARTS: usize = 8;

/// The largest `meta`, encoded.
pub(super) const MAX_META: usize = 4 * 1024;

/// What a manifest says it is.
pub(super) const MANIFEST: &str = "og.slot";

pub(super) fn valid_slot(slot: &str) -> Result<(), String> {
    if slot.len() <= MAX_SLOT_NAME && valid_key(slot) {
        Ok(())
    } else {
        Err(format!(
            "'{slot}' is not a slot name: 1 to {MAX_SLOT_NAME} of letters, digits, '.', '_' and '-'"
        ))
    }
}

/// `text` cut on character boundaries into parts whose JSON string is at
/// most a store value.
pub(super) fn split(text: &str) -> Vec<&str> {
    let budget = MAX_VALUE - 2;
    let mut parts = Vec::new();
    let (mut start, mut size) = (0, 0);
    for (at, c) in text.char_indices() {
        let n = match c {
            '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
            c if (c as u32) < 0x20 => 6,
            c => c.len_utf8(),
        };
        if size + n > budget {
            parts.push(&text[start..at]);
            (start, size) = (at, 0);
        }
        size += n;
    }
    if start < text.len() || parts.is_empty() {
        parts.push(&text[start..]);
    }
    parts
}

pub(super) fn checksum(text: &str) -> String {
    format!("{:016x}", og_core::hash::hash_bytes(text.as_bytes()))
}

pub(super) fn part_key(slot: &str, bank: &str, i: usize) -> String {
    format!("{slot}.{bank}{i}")
}

pub(super) fn start_slot(
    world: u32,
    method: &str,
    slot: &str,
    args: WireValue,
    op: SlotOp,
) -> Result<u32, String> {
    let tick = tick_now(world)?;
    with(world, |p| {
        let outer = issue(p, method, args, tick, false, true)?;
        let get = match issue(
            p,
            "store.get",
            wobj([("key", WireValue::String(slot.into()))]),
            tick,
            false,
            false,
        ) {
            Ok(id) => id,
            Err(e) => {
                p.log.remove(&outer);
                return Err(e);
            }
        };
        p.sub.insert(get, outer);
        p.slots.insert(
            outer,
            SlotCall {
                slot: slot.to_string(),
                stage: Stage::Manifest(op),
            },
        );
        Ok(outer)
    })
}

pub fn og_platform_save_slot(world: u32, desc: Option<&[u8]>) -> Result<u32, String> {
    let d: crate::host::wire::SaveSlotDesc = crate::host::wire::decode(desc, "desc")?;
    let slot = d.slot;
    valid_slot(&slot)?;
    let text = d.text;
    let parts = split(&text).len();
    if parts > MAX_PARTS {
        return Err(format!(
            "the text is {} bytes, {parts} parts of a store key's 64 KiB; a slot holds at most {MAX_PARTS} (512 KiB): save a selection (world.snapshot's SnapshotDesc) of what the game keeps",
            text.len()
        ));
    }
    let meta = d.meta;
    let meta_size = crate::host::wire::encode_value(&meta).len();
    if meta_size > MAX_META {
        return Err(format!(
            "the meta is {meta_size} bytes encoded; a slot's meta is at most {MAX_META}"
        ));
    }
    let args = wobj([
        ("slot", WireValue::String(slot.clone())),
        ("bytes", WireValue::Number(text.len() as f64)),
        ("parts", WireValue::Number(parts as f64)),
        ("meta", meta.clone()),
    ]);
    start_slot(world, "slot.save", &slot, args, SlotOp::Save { text, meta })
}

pub fn og_platform_load_slot(world: u32, desc: Option<&[u8]>) -> Result<u32, String> {
    let d: crate::host::wire::LoadSlotDesc = crate::host::wire::decode(desc, "desc")?;
    let slot = d.slot;
    valid_slot(&slot)?;
    let meta_only = d.meta_only;
    let args = wobj([
        ("slot", WireValue::String(slot.clone())),
        ("metaOnly", WireValue::Bool(meta_only)),
    ]);
    start_slot(world, "slot.load", &slot, args, SlotOp::Load { meta_only })
}

pub(super) fn failure(code: &str, message: String) -> Answer {
    Answer {
        ok: false,
        data: WireValue::Null,
        error: Some(PlatformError {
            code: code.to_string(),
            message,
            retryable: RETRYABLE.contains(&code),
            revision: 0,
        }),
        time: 0.0,
        clock: None,
        tick: 0,
    }
}

fn ok_answer(data: WireValue) -> Answer {
    Answer {
        ok: true,
        data,
        error: None,
        time: 0.0,
        clock: None,
        tick: 0,
    }
}

/// A store call's failure as the slot call's, with the slot named.
pub(super) fn failed_with(answer: &Answer, what: &str) -> Answer {
    let mut a = answer.clone();
    let e = a.error.get_or_insert_with(|| PlatformError {
        code: "failed".into(),
        message: String::new(),
        retryable: false,
        revision: 0,
    });
    e.message = format!("{what}: {}", e.message);
    a
}

/// Advances the slot call that made store call `sub`, now answered with
/// `answer`: Some(the slot call and its answer) when it is done.
pub(super) fn advance_slot(
    p: &mut Platform,
    sub: u32,
    answer: &Answer,
    tick: u64,
) -> Option<(u32, Answer)> {
    let outer = p.sub.remove(&sub)?;
    let mut call = p.slots.remove(&outer)?;
    let ok = answer.ok;
    let slot = call.slot.clone();
    let done = |v: Answer| Some((outer, v));
    match call.stage {
        Stage::Manifest(op) => {
            if !ok {
                return done(failed_with(answer, &format!("reading slot '{slot}'")));
            }
            let value = wfield(&answer.data, "value")
                .cloned()
                .unwrap_or(WireValue::Null);
            let revision = wu64(&answer.data, "revision").unwrap_or(0);
            let is_manifest = wu64(&value, MANIFEST) == Some(1);
            match op {
                SlotOp::Load { meta_only } => {
                    if matches!(value, WireValue::Null) {
                        return done(ok_answer(wobj([
                            ("slot", WireValue::String(slot)),
                            ("text", WireValue::Null),
                            ("meta", WireValue::Null),
                            ("parts", WireValue::Number(0.0)),
                            ("bytes", WireValue::Number(0.0)),
                            ("revision", WireValue::Number(0.0)),
                        ])));
                    }
                    if !is_manifest {
                        return done(failure(
                            "invalid",
                            format!(
                                "the key '{slot}' holds no slot manifest: write the slot with og.platform.saveSlot"
                            ),
                        ));
                    }
                    let parts = wu64(&value, "parts").unwrap_or(0) as usize;
                    let bank = wstr(&value, "bank").unwrap_or("a").to_string();
                    if meta_only || parts == 0 {
                        return done(ok_answer(wobj([
                            ("slot", WireValue::String(slot)),
                            (
                                "text",
                                if meta_only {
                                    WireValue::Null
                                } else {
                                    WireValue::String(String::new())
                                },
                            ),
                            (
                                "meta",
                                wfield(&value, "meta").cloned().unwrap_or(WireValue::Null),
                            ),
                            ("parts", WireValue::Number(parts as f64)),
                            (
                                "bytes",
                                WireValue::Number(wu64(&value, "bytes").unwrap_or(0) as f64),
                            ),
                            ("revision", WireValue::Number(revision as f64)),
                        ])));
                    }
                    let mut subs = Vec::new();
                    for i in 0..parts.min(MAX_PARTS) {
                        match issue(
                            p,
                            "store.get",
                            wobj([("key", WireValue::String(part_key(&slot, &bank, i)))]),
                            tick,
                            false,
                            false,
                        ) {
                            Ok(id) => {
                                p.sub.insert(id, outer);
                                subs.push(id);
                            }
                            Err(e) => return done(failure("failed", e)),
                        }
                    }
                    call.stage = Stage::Read {
                        parts: subs,
                        got: IdMap::new(),
                        manifest: value,
                        revision,
                    };
                }
                SlotOp::Save { text, meta } => {
                    if !matches!(value, WireValue::Null) && !is_manifest {
                        return done(failure(
                            "invalid",
                            format!(
                                "the key '{slot}' holds something else than a slot: save the slot under another name"
                            ),
                        ));
                    }
                    let bank = if wstr(&value, "bank") == Some("a") {
                        "b"
                    } else {
                        "a"
                    };
                    let parts = split(&text);
                    let mut left = BTreeSet::new();
                    for (i, part) in parts.iter().enumerate() {
                        let args = wobj([
                            ("key", WireValue::String(part_key(&slot, bank, i))),
                            ("value", WireValue::String((*part).to_string())),
                            ("revision", WireValue::Number(0.0)),
                            ("create", WireValue::Bool(false)),
                        ]);
                        match issue(p, "store.set", args, tick, false, false) {
                            Ok(id) => {
                                p.sub.insert(id, outer);
                                left.insert(id);
                            }
                            Err(e) => return done(failure("failed", e)),
                        }
                    }
                    let manifest = wobj([
                        (MANIFEST, WireValue::Number(1.0)),
                        ("bank", WireValue::String(bank.into())),
                        ("parts", WireValue::Number(parts.len() as f64)),
                        ("bytes", WireValue::Number(text.len() as f64)),
                        ("hash", WireValue::String(checksum(&text))),
                        ("meta", meta),
                    ]);
                    call.stage = Stage::Parts {
                        left,
                        manifest,
                        revision,
                    };
                }
            }
        }
        Stage::Parts {
            mut left,
            manifest,
            revision,
        } => {
            left.remove(&sub);
            if !ok {
                // The parts still in flight are no one's now.
                for id in &left {
                    p.sub.remove(id);
                }
                return done(failed_with(answer, &format!("writing slot '{slot}'")));
            }
            if left.is_empty() {
                // At the revision read: another save landing meanwhile is a
                // conflict, and a slot never written must still be new.
                let parts = wu64(&manifest, "parts").unwrap_or(0) as usize;
                let bytes = wu64(&manifest, "bytes").unwrap_or(0) as usize;
                let args = wobj([
                    ("key", WireValue::String(slot.clone())),
                    ("value", manifest),
                    ("revision", WireValue::Number(revision as f64)),
                    ("create", WireValue::Bool(revision == 0)),
                ]);
                match issue(p, "store.set", args, tick, false, false) {
                    Ok(id) => {
                        p.sub.insert(id, outer);
                        call.stage = Stage::Write { parts, bytes };
                    }
                    Err(e) => return done(failure("failed", e)),
                }
            } else {
                call.stage = Stage::Parts {
                    left,
                    manifest,
                    revision,
                };
            }
        }
        Stage::Write { parts, bytes } => {
            if !ok {
                let mut a = failed_with(answer, &format!("writing slot '{slot}'"));
                if let Some(e) = &mut a.error
                    && e.code == "conflict"
                {
                    e.message = format!(
                        "another save of slot '{slot}' landed while this one was written: the slot holds that one; load it, or save again"
                    );
                }
                return done(a);
            }
            return done(ok_answer(wobj([
                ("slot", WireValue::String(slot)),
                ("parts", WireValue::Number(parts as f64)),
                ("bytes", WireValue::Number(bytes as f64)),
                (
                    "revision",
                    WireValue::Number(wu64(&answer.data, "revision").unwrap_or(0) as f64),
                ),
            ])));
        }
        Stage::Read {
            parts,
            mut got,
            manifest,
            revision,
        } => {
            if !ok {
                for id in &parts {
                    p.sub.remove(id);
                }
                return done(failed_with(answer, &format!("reading slot '{slot}'")));
            }
            got.insert(sub, wstr(&answer.data, "value").unwrap_or("").to_string());
            if got.len() < parts.len() {
                call.stage = Stage::Read {
                    parts,
                    got,
                    manifest,
                    revision,
                };
            } else {
                let text: String = parts
                    .iter()
                    .filter_map(|id| got.get(id).map(String::as_str))
                    .collect();
                let whole = Some(text.len() as u64) == wu64(&manifest, "bytes")
                    && wstr(&manifest, "hash") == Some(checksum(&text).as_str());
                if !whole {
                    return done(failure(
                        "invalid",
                        format!(
                            "slot '{slot}''s parts do not match its manifest (two devices saving it at once): save the slot again"
                        ),
                    ));
                }
                return done(ok_answer(wobj([
                    ("slot", WireValue::String(slot)),
                    ("text", WireValue::String(text.clone())),
                    (
                        "meta",
                        wfield(&manifest, "meta")
                            .cloned()
                            .unwrap_or(WireValue::Null),
                    ),
                    ("parts", WireValue::Number(parts.len() as f64)),
                    ("bytes", WireValue::Number(text.len() as f64)),
                    ("revision", WireValue::Number(revision as f64)),
                ])));
            }
        }
    }
    p.slots.insert(outer, call);
    None
}
