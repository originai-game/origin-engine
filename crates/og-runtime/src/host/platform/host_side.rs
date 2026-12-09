//! The host's side (lifecycle members): notices in, the queue out, answers in.

use super::*;
use crate::host::wire::{
    self, PlatformHostAnswer, PlatformHostCall, PlatformHostError, PlatformHostInfo,
    PlatformHostNotice,
};

fn valid_time(t: Option<f64>) -> Option<f64> {
    t.filter(|v| v.is_finite() && *v > 0.0)
}

fn info_wire(info: &PlatformHostInfo) -> WireValue {
    let mut map = BTreeMap::new();
    map.insert("host".into(), WireValue::String(info.host.clone()));
    map.insert(
        "capabilities".into(),
        WireValue::Array(
            info.capabilities
                .iter()
                .cloned()
                .map(WireValue::String)
                .collect(),
        ),
    );
    if let Some(t) = info.time {
        map.insert("time".into(), WireValue::Number(t));
    }
    if let Some(c) = &info.clock {
        map.insert("clock".into(), WireValue::String(c.clone()));
    }
    WireValue::Object(map)
}

fn notice_wire(notice: &PlatformHostNotice) -> WireValue {
    let mut map = BTreeMap::new();
    if let Some(k) = notice.kind {
        map.insert("kind".into(), WireValue::String(k.as_str().into()));
    }
    map.insert("data".into(), notice.data.clone());
    if let Some(t) = notice.time {
        map.insert("time".into(), WireValue::Number(t));
    }
    if let Some(c) = &notice.clock {
        map.insert("clock".into(), WireValue::String(c.clone()));
    }
    WireValue::Object(map)
}

fn answer_wire(answer: &PlatformHostAnswer) -> WireValue {
    let mut map = BTreeMap::new();
    if let Some(ok) = answer.ok {
        map.insert("ok".into(), WireValue::Bool(ok));
    }
    map.insert("data".into(), answer.data.clone());
    if let Some(e) = &answer.error {
        let mut em = BTreeMap::new();
        em.insert("code".into(), WireValue::String(e.code.clone()));
        em.insert("message".into(), WireValue::String(e.message.clone()));
        if let Some(r) = e.retryable {
            em.insert("retryable".into(), WireValue::Bool(r));
        }
        if let Some(rev) = e.revision {
            em.insert("revision".into(), WireValue::Number(f64::from(rev)));
        }
        map.insert("error".into(), WireValue::Object(em));
    }
    if let Some(t) = answer.time {
        map.insert("time".into(), WireValue::Number(t));
    }
    if let Some(c) = &answer.clock {
        map.insert("clock".into(), WireValue::String(c.clone()));
    }
    WireValue::Object(map)
}

/// Unasked host input: `{ kind, data, time? }`, applied at the next tick's
/// start (og.PlatformNotice). False for a malformed notice, an unknown kind
/// or data over the answers' cap.
pub fn og_platform_notify(engine: u32, notice: &[u8]) -> bool {
    if notice.len() > services::MAX_NOTICE {
        return false;
    }
    let Ok(notice) = wire::decode::<PlatformHostNotice>(Some(notice), "notice") else {
        return false;
    };
    if notice.kind.is_none() {
        return false;
    }
    let journal = notice_wire(&notice);
    let tick = tick_now(engine).unwrap_or(0);
    with(engine, |p| {
        p.handed(tick, "notice", 0, &journal);
        p.notices_in.push(notice);
    });
    true
}

/// Whether any platform calls are queued for the host (`FrameHeader` gate).
pub(crate) fn has_outbox(engine: u32) -> bool {
    with(engine, |p| !p.outbox.is_empty())
}

/// The calls made since the last take: `[{ request, method, args, tick }]`.
pub fn og_platform_take(engine: u32) -> Vec<PlatformHostCall> {
    with(engine, |p| {
        let ids = std::mem::take(&mut p.outbox);
        ids.into_iter()
            .filter_map(|id| {
                let r = p.log.get(&id)?;
                Some(PlatformHostCall {
                    request: id,
                    method: r.method.clone(),
                    args: r.args.clone(),
                    tick: r.tick as f64,
                })
            })
            .collect()
    })
}

/// Answers one call; applied at the next tick's start. False for an
/// unknown, one-way or already answered request, or a malformed answer.
/// An answer longer than [`MAX_ANSWER`] answers the call with a
/// `too_large` error instead.
pub fn og_platform_answer(engine: u32, request: u32, answer: &[u8]) -> bool {
    let applied = if answer.len() > MAX_ANSWER {
        PlatformHostAnswer {
            ok: Some(false),
            data: WireValue::Null,
            error: Some(PlatformHostError {
                code: "too_large".into(),
                message: format!(
                    "the host's answer is {} bytes encoded; an answer is at most {MAX_ANSWER}",
                    answer.len()
                ),
                retryable: Some(false),
                revision: None,
            }),
            time: None,
            clock: None,
        }
    } else {
        let Ok(decoded) = wire::decode::<PlatformHostAnswer>(Some(answer), "answer") else {
            return false;
        };
        if decoded.ok.is_none() {
            return false;
        }
        decoded
    };
    let Some(ok) = applied.ok else {
        return false;
    };
    let journal = answer_wire(&applied);
    let time = valid_time(applied.time).unwrap_or(0.0);
    let error = (!ok).then(|| {
        let e = applied.error.unwrap_or_default();
        let code = if e.code.is_empty() {
            "failed".to_string()
        } else {
            e.code
        };
        let retryable = e
            .retryable
            .unwrap_or_else(|| RETRYABLE.contains(&code.as_str()));
        PlatformError {
            code,
            message: e.message,
            retryable,
            revision: e.revision.unwrap_or(0),
        }
    });
    let parsed = Answer {
        ok,
        data: if ok { applied.data } else { WireValue::Null },
        error,
        time,
        clock: applied.clock,
        tick: 0,
    };
    let tick = tick_now(engine).unwrap_or(0);
    with(engine, |p| {
        let open = p
            .log
            .get(&request)
            .is_some_and(|r| r.answer.is_none() && !r.oneway && !r.internal)
            && !p.inbox.iter().any(|(id, _)| *id == request);
        if open {
            p.handed(tick, "answer", request, &journal);
            p.inbox.push((request, parsed));
        }
        open
    })
}

/// Deliver one streaming chunk `{ seq, data, done }` for an open platform call;
/// applied at the start of the next tick (`og.PlatformChunk`).
pub fn og_platform_chunk(engine: u32, request: u32, chunk: &[u8]) -> bool {
    if chunk.len() > MAX_ANSWER {
        return false;
    }
    let Ok(val) = wire::decode::<WireValue>(Some(chunk), "chunk") else {
        return false;
    };
    let seq = match wu64(&val, "seq") {
        Some(n) if n <= u64::from(u32::MAX) => n as u32,
        _ => return false,
    };
    let data = wfield(&val, "data").cloned().unwrap_or(WireValue::Null);
    let done = match wfield(&val, "done") {
        Some(WireValue::Bool(b)) => *b,
        None => false,
        _ => return false,
    };
    let tick = tick_now(engine).unwrap_or(0);
    with(engine, |p| {
        let open = p
            .log
            .get(&request)
            .is_some_and(|r| r.answer.is_none() && !r.oneway && !r.internal);
        if open {
            p.handed(tick, "chunk", request, &val);
            p.chunks_in.push(IncomingChunk {
                request,
                seq,
                data,
                done,
            });
        }
        open
    })
}

/// What answers this engine's calls: `{ host, capabilities, time?, clock? }`.
/// The time (UTC ms) is the host's now, between ticks: `now` reads it from
/// the current tick on.
pub fn og_platform_set_host(engine: u32, info: &[u8]) {
    let Ok(info) = wire::decode::<PlatformHostInfo>(Some(info), "info") else {
        return;
    };
    let journal = info_wire(&info);
    let tick = tick_now(engine).unwrap_or(0);
    let ms = tick_ms(engine);
    with(engine, |p| {
        p.handed(tick, "host", 0, &journal);
        if let Some(t) = valid_time(info.time) {
            rebase(p, t, tick, info.clock.as_deref(), ms);
        }
        if let Some(c) = info.clock {
            p.clock = Some(c);
        }
        p.host = Some(info.host);
        p.capabilities = info.capabilities;
    });
}
