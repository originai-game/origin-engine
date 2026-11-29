//! The host's side (lifecycle members): notices in, the queue out, answers in.

use super::*;
use crate::host::wire::{
    self, PlatformHostAnswer, PlatformHostCall, PlatformHostInfo, PlatformHostNotice,
};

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
    let v = notice.to_json();
    let tick = tick_now(engine).unwrap_or(0);
    with(engine, |p| {
        p.handed(tick, "notice", 0, &v);
        p.notices_in.push(v);
    });
    true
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
                    args: r.args.clone().into(),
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
    let v = if answer.len() > MAX_ANSWER {
        json!({ "ok": false, "error": { "code": "too_large", "message": format!(
            "the host's answer is {} bytes encoded; an answer is at most {MAX_ANSWER}",
            answer.len()
        ) } })
    } else {
        let Ok(answer) = wire::decode::<PlatformHostAnswer>(Some(answer), "answer") else {
            return false;
        };
        if answer.ok.is_none() {
            return false;
        }
        answer.to_json()
    };
    if v["ok"].as_bool().is_none() {
        return false;
    }
    let tick = tick_now(engine).unwrap_or(0);
    with(engine, |p| {
        let open = p
            .log
            .get(&request)
            .is_some_and(|r| r.answer.is_none() && !r.oneway && !r.internal)
            && !p.inbox.iter().any(|(id, _)| *id == request);
        if open {
            p.handed(tick, "answer", request, &v);
            p.inbox.push((request, v));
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
    let v = info.to_json();
    let tick = tick_now(engine).unwrap_or(0);
    let ms = tick_ms(engine);
    with(engine, |p| {
        p.handed(tick, "host", 0, &v);
        if let Some(t) = time_of(&v) {
            rebase(p, t, tick, v["clock"].as_str(), ms);
        }
        if let Some(c) = v["clock"].as_str() {
            p.clock = Some(c.to_string());
        }
        p.host = Some(info.host);
        p.capabilities = info.capabilities;
    });
}
