//! What a call came to: its result, the answers still withheld, the host's info and a notice.

use super::*;
use serde_json::json;

pub(super) fn result_of(id: u32, r: &Record) -> Option<PlatformResult> {
    let a = r.answer.as_ref()?;
    Some(PlatformResult {
        request: id,
        method: r.method.clone(),
        ok: a.ok,
        data: if a.ok {
            a.data.clone()
        } else {
            WireValue::Null
        },
        error: a.error.clone(),
        tick: a.tick as u32,
        time: a.time,
    })
}

/// Whether the running system may not hear platform answers and notices:
/// inside a running lockstep or rollback session, a system that writes
/// shared state (anything with `StateScope::Sim`). An answer is this peer's alone,
/// so applying it to shared state would make this world differ from the
/// other peers'; such a system hears nothing, and the engine logs it once.
pub(crate) fn withheld(world: u32) -> bool {
    let Some(f) = running(world) else {
        return false;
    };
    if !crate::bind::net::session_running(world) {
        return false;
    }
    let Ok(eng) = engine(world) else {
        return false;
    };
    let session = |n: &str| crate::engine::schema_scope(n) == og_core::StateScope::Session;
    let mut st = eng.state.borrow_mut();
    let Some(s) = st.systems.get(f.system) else {
        return false;
    };
    let Some(write) = s.writes.iter().find(|w| !session(w)).cloned() else {
        return false;
    };
    let system = s.name.clone();
    if st
        .undeclared_logged
        .insert(format!("{system} platform session"))
    {
        let tick = tick_now(world).unwrap_or(0);
        st.log.push(json!({ "tick": tick, "warning": true, "text": format!(
            "system '{system}' writes '{write}', shared state, so in this lockstep session it hears no platform answer or notice: they are this peer's alone. Read them in a system that writes none, and carry what every peer must see in og.PlayerInput (og.net.submit)"
        ) }));
    }
    true
}

pub fn og_platform_result(world: u32, request: u32) -> Option<PlatformResult> {
    let committed = with(world, |p| p.committed_in_lockstep.contains(&request));
    if !committed && withheld(world) {
        return None;
    }
    with(world, |p| {
        p.log.get(&request).and_then(|r| result_of(request, r))
    })
}

pub fn og_platform_chunk_data(world: u32, request: u32, seq: u32) -> Option<WireValue> {
    let committed = with(world, |p| p.committed_in_lockstep.contains(&request));
    if !committed && withheld(world) {
        return None;
    }
    with(world, |p| {
        p.chunks.get(&(request, seq)).map(|(_, data)| data.clone())
    })
}

pub fn og_platform_set_journal_enabled(world: u32, enabled: bool) {
    with(world, |p| {
        p.journal_enabled = enabled;
        if !enabled {
            p.journal.clear();
        }
    });
}

pub fn og_platform_commit_lockstep(world: u32, request: u32) {
    with(world, |p| {
        p.committed_in_lockstep.insert(request);
    });
}

/// `og.platform.journal`: `[{ tick, kind, request, value }]`, oldest first.
pub fn og_platform_journal(world: u32) -> Vec<PlatformHanded> {
    with(world, |p| p.journal.clone())
}

pub fn og_platform_info(world: u32) -> PlatformInfo {
    with(world, |p| PlatformInfo {
        host: p.host.clone().unwrap_or_else(|| "none".into()),
        capabilities: p.capabilities.clone(),
        pending: p
            .log
            .values()
            .filter(|r| r.answer.is_none() && !r.oneway)
            .count() as u32,
        clock: p.clock.clone().unwrap_or_else(|| "none".into()),
    })
}

pub fn og_platform_notice(world: u32, notice: u32) -> Option<PlatformNoticeData> {
    if withheld(world) {
        return None;
    }
    with(world, |p| {
        p.notices.get(&notice).map(|n| PlatformNoticeData {
            notice,
            kind: n.kind.clone(),
            data: n.data.clone(),
            tick: n.tick as u32,
            time: n.time,
        })
    })
}
