//! Authoritative game server host boundary (`og.server`): queued queries,
//! mutations and actions answered by the host and applied at tick boundaries,
//! plus server-pushed notices. Every host answer and notice is recorded in
//! `og.platform.journal` so replays remain deterministic.

use crate::engine::engine;
use crate::host::platform::{journal_handed, tick_now, withheld};
use crate::host::wire::{
    self, ServerCallKind, ServerError, ServerHostAnswer, ServerHostCall, ServerHostError,
    ServerHostInfo, ServerHostNotice, ServerInfo, ServerNoticeData, ServerResult, WireValue,
};
use og_core::IdMap;
use og_ecs::{SystemDesc, World};
use serde_json::json;
use std::cell::RefCell;
use std::collections::BTreeMap;

/// The system's name in the schedule (before game systems, beside `og.platform`).
pub const SERVER_SYSTEM: &str = "og.server";
/// `og.ServerAnswered`: lazily registered when a game names it.
pub const ANSWERED: &str = "og.ServerAnswered";
/// `og.ServerNotice`: lazily registered when a game names it.
pub const NOTICE: &str = "og.ServerNotice";

const MAX_LOG: usize = 512;
const MAX_PENDING: usize = 256;
const MAX_ARGS: usize = 256 * 1024;
const MAX_ANSWER: usize = 1024 * 1024;
const MAX_NOTICE: usize = 256 * 1024;
const KEEP_NOTICES: usize = 256;

const RETRYABLE: &[&str] = &["offline", "timeout", "unavailable", "rate_limited"];

struct Notice {
    name: String,
    data: WireValue,
    time: f64,
    tick: u64,
}

struct Answer {
    ok: bool,
    data: WireValue,
    error: Option<ServerError>,
    time: f64,
    tick: u64,
}

struct Record {
    kind: ServerCallKind,
    method: String,
    args: WireValue,
    idempotency_key: String,
    tick: u64,
    answer: Option<Answer>,
}

#[derive(Default)]
pub(crate) struct Server {
    next: u32,
    outbox: Vec<u32>,
    inbox: Vec<(u32, Answer)>,
    log: IdMap<u32, Record>,
    host: Option<String>,
    connected: bool,
    player: String,
    name: String,
    notices_in: Vec<ServerHostNotice>,
    notices: BTreeMap<u32, Notice>,
    next_notice: u32,
}

pub(crate) type ModuleState = RefCell<Server>;

fn with<T>(engine_id: u32, f: impl FnOnce(&mut Server) -> T) -> T {
    match engine(engine_id) {
        Ok(eng) => f(&mut eng.modules.server.borrow_mut()),
        Err(_) => f(&mut Server::default()),
    }
}

fn valid_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn kind_name(kind: ServerCallKind) -> &'static str {
    match kind {
        ServerCallKind::Query => "query",
        ServerCallKind::Mutation => "mutation",
        ServerCallKind::Action => "action",
    }
}

fn issue(
    world: u32,
    kind: ServerCallKind,
    method: String,
    args: Option<&[u8]>,
) -> Result<u32, String> {
    if !valid_name(&method) {
        return Err(format!(
            "'{method}' is not a server method name: 1 to 64 of letters, digits, '.', '_' and '-'"
        ));
    }
    if let Some(bytes) = args
        && bytes.len() > MAX_ARGS
    {
        return Err(format!(
            "server call arguments are {} bytes; at most {MAX_ARGS}",
            bytes.len()
        ));
    }
    let decoded = match args {
        Some(bytes) => wire::decode::<WireValue>(Some(bytes), "args")?,
        None => WireValue::Object(Default::default()),
    };
    let tick = tick_now(world)?;
    with(world, |s| {
        let waiting = s.log.values().filter(|r| r.answer.is_none()).count();
        if waiting >= MAX_PENDING {
            return Err(format!(
                "{method}: {waiting} server calls are waiting for answers; at most {MAX_PENDING} wait at once"
            ));
        }
        s.next = s.next.wrapping_add(1).max(1);
        let id = s.next;
        let idempotency_key = format!("t{tick}-r{id}");
        s.log.insert(
            id,
            Record {
                kind,
                method,
                args: decoded,
                idempotency_key,
                tick,
                answer: None,
            },
        );
        s.outbox.push(id);
        while s.log.len() > MAX_LOG {
            let Some(&oldest) = s
                .log
                .iter()
                .filter(|(_, r)| r.answer.is_some())
                .map(|(k, _)| k)
                .min()
            else {
                break;
            };
            s.log.remove(&oldest);
        }
        Ok(id)
    })
}

pub fn og_server_query(world: u32, method: String, args: Option<&[u8]>) -> Result<u32, String> {
    issue(world, ServerCallKind::Query, method, args)
}

pub fn og_server_mutate(world: u32, method: String, args: Option<&[u8]>) -> Result<u32, String> {
    issue(world, ServerCallKind::Mutation, method, args)
}

pub fn og_server_action(world: u32, method: String, args: Option<&[u8]>) -> Result<u32, String> {
    issue(world, ServerCallKind::Action, method, args)
}

pub fn og_server_result(world: u32, request: u32) -> Option<ServerResult> {
    if withheld(world) {
        return None;
    }
    with(world, |s| {
        let r = s.log.get(&request)?;
        let a = r.answer.as_ref()?;
        Some(ServerResult {
            request,
            method: r.method.clone(),
            kind: kind_name(r.kind).into(),
            ok: a.ok,
            data: if a.ok {
                a.data.clone()
            } else {
                WireValue::Null
            },
            error: a.error.clone(),
            tick: a.tick as u32,
            time_ms: a.time,
        })
    })
}

pub fn og_server_notice(world: u32, notice: u32) -> Option<ServerNoticeData> {
    if withheld(world) {
        return None;
    }
    with(world, |s| {
        s.notices.get(&notice).map(|n| ServerNoticeData {
            notice,
            name: n.name.clone(),
            data: n.data.clone(),
            tick: n.tick as u32,
            time_ms: n.time,
        })
    })
}

pub fn og_server_info(world: u32) -> ServerInfo {
    with(world, |s| ServerInfo {
        host: s.host.clone().unwrap_or_else(|| "none".into()),
        connected: s.connected,
        pending: s.log.values().filter(|r| r.answer.is_none()).count() as u32,
        player: s.player.clone(),
        name: s.name.clone(),
    })
}

pub(crate) fn has_outbox(engine_id: u32) -> bool {
    with(engine_id, |s| !s.outbox.is_empty())
}

pub fn og_server_take(engine_id: u32) -> Vec<ServerHostCall> {
    with(engine_id, |s| {
        let ids = std::mem::take(&mut s.outbox);
        ids.into_iter()
            .filter_map(|id| {
                let r = s.log.get(&id)?;
                Some(ServerHostCall {
                    request: id,
                    kind: r.kind,
                    method: r.method.clone(),
                    args: r.args.clone(),
                    idempotency_key: r.idempotency_key.clone(),
                    tick: r.tick as f64,
                })
            })
            .collect()
    })
}

fn answer_wire(answer: &ServerHostAnswer) -> WireValue {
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
        map.insert("error".into(), WireValue::Object(em));
    }
    if let Some(t) = answer.time {
        map.insert("time".into(), WireValue::Number(t));
    }
    WireValue::Object(map)
}

fn host_info_wire(info: &ServerHostInfo) -> WireValue {
    let mut map = BTreeMap::new();
    map.insert("host".into(), WireValue::String(info.host.clone()));
    map.insert("connected".into(), WireValue::Bool(info.connected));
    map.insert("player".into(), WireValue::String(info.player.clone()));
    map.insert("name".into(), WireValue::String(info.name.clone()));
    WireValue::Object(map)
}

fn notice_wire(notice: &ServerHostNotice) -> WireValue {
    let mut map = BTreeMap::new();
    map.insert("name".into(), WireValue::String(notice.name.clone()));
    map.insert("data".into(), notice.data.clone());
    if let Some(t) = notice.time {
        map.insert("time".into(), WireValue::Number(t));
    }
    WireValue::Object(map)
}

pub fn og_server_answer(engine_id: u32, request: u32, answer: &[u8]) -> bool {
    let applied = if answer.len() > MAX_ANSWER {
        ServerHostAnswer {
            ok: Some(false),
            data: WireValue::Null,
            error: Some(ServerHostError {
                code: "too_large".into(),
                message: format!(
                    "the server answer is {} bytes encoded; at most {MAX_ANSWER}",
                    answer.len()
                ),
                retryable: Some(false),
            }),
            time: None,
        }
    } else {
        let Ok(decoded) = wire::decode::<ServerHostAnswer>(Some(answer), "server answer") else {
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
    let time = applied
        .time
        .filter(|t| t.is_finite() && *t > 0.0)
        .unwrap_or(0.0);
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
        ServerError {
            code,
            message: e.message,
            retryable,
        }
    });
    let parsed = Answer {
        ok,
        data: if ok { applied.data } else { WireValue::Null },
        error,
        time,
        tick: 0,
    };
    let tick = tick_now(engine_id).unwrap_or(0);
    let accepted = with(engine_id, |s| {
        let open = s.log.get(&request).is_some_and(|r| r.answer.is_none())
            && !s.inbox.iter().any(|(id, _)| *id == request);
        if open {
            s.inbox.push((request, parsed));
        }
        open
    });
    if accepted {
        journal_handed(engine_id, tick, "server_answer", request, &journal);
    }
    accepted
}

pub fn og_server_set_host(engine_id: u32, info: &[u8]) {
    let Ok(info) = wire::decode::<ServerHostInfo>(Some(info), "server info") else {
        return;
    };
    let tick = tick_now(engine_id).unwrap_or(0);
    let journal = host_info_wire(&info);
    with(engine_id, |s| {
        s.host = Some(info.host);
        s.connected = info.connected;
        s.player = info.player;
        s.name = info.name;
    });
    journal_handed(engine_id, tick, "server_host", 0, &journal);
}

pub fn og_server_notify(engine_id: u32, notice: &[u8]) -> bool {
    if notice.len() > MAX_NOTICE {
        return false;
    }
    let Ok(decoded) = wire::decode::<ServerHostNotice>(Some(notice), "server notice") else {
        return false;
    };
    if !valid_name(&decoded.name) {
        return false;
    }
    let tick = tick_now(engine_id).unwrap_or(0);
    let journal = notice_wire(&decoded);
    with(engine_id, |s| s.notices_in.push(decoded));
    journal_handed(engine_id, tick, "server_notice", 0, &journal);
    true
}

/// Mounts the `og.server` tick-boundary delivery system. Neither event type is
/// eagerly registered so worlds that never name `og.ServerAnswered` or
/// `og.ServerNotice` keep their exact type table and world hash.
pub(crate) fn mount(world: &mut World, mount: crate::engine::Mount<'_>) -> Result<(), String> {
    let engine_id = mount.id;
    world
        .add_system(SystemDesc::new(SERVER_SYSTEM), move |ctx| {
            let tick = ctx.time().tick;
            let arrived = with(engine_id, |s| {
                let mut arrived = Vec::new();
                for (id, mut ans) in std::mem::take(&mut s.inbox) {
                    ans.tick = tick;
                    let ok = ans.ok;
                    if let Some(r) = s.log.get_mut(&id) {
                        r.answer = Some(ans);
                        arrived.push((id, ok));
                    }
                }
                arrived
            });
            let notices = with(engine_id, |s| {
                let mut out = Vec::new();
                for n in std::mem::take(&mut s.notices_in) {
                    s.next_notice = s.next_notice.wrapping_add(1).max(1);
                    let id = s.next_notice;
                    let time = n.time.filter(|t| t.is_finite() && *t > 0.0).unwrap_or(0.0);
                    s.notices.insert(
                        id,
                        Notice {
                            name: n.name,
                            data: n.data,
                            time,
                            tick,
                        },
                    );
                    while s.notices.len() > KEEP_NOTICES {
                        s.notices.pop_first();
                    }
                    out.push(id);
                }
                out
            });
            if !arrived.is_empty()
                && let Ok(id) = ctx.id_by_name(ANSWERED)
            {
                let layout = engine(engine_id)
                    .ok()
                    .and_then(|e| e.state.borrow().layouts.get(ANSWERED).cloned());
                if let Some(layout) = layout {
                    for (request, ok) in arrived {
                        let bytes = layout
                            .encode(None, Some(&json!({ "request": request, "ok": ok })))
                            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e))?;
                        ctx.send_bytes(id, &bytes)?;
                    }
                }
            }
            if !notices.is_empty()
                && let Ok(id) = ctx.id_by_name(NOTICE)
            {
                let layout = engine(engine_id)
                    .ok()
                    .and_then(|e| e.state.borrow().layouts.get(NOTICE).cloned());
                if let Some(layout) = layout {
                    for notice in notices {
                        let bytes = layout
                            .encode(None, Some(&json!({ "notice": notice })))
                            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e))?;
                        ctx.send_bytes(id, &bytes)?;
                    }
                }
            }
            Ok(())
        })
        .map_err(|e| e.reason().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::platform::og_platform_journal;
    use crate::host::wire::encode_value;
    use crate::{
        Dispatch, Fetch, Hooks, og_engine_advance, og_engine_create, og_engine_destroy,
        og_game_game, og_host_begin_bundle, set_hooks,
    };
    use serde_json::{Value, json};
    use std::rc::Rc;

    struct NoHooks;
    impl Hooks for NoHooks {
        fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
            Ok(Value::Null)
        }
        fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
            Fetch::Failed(path.into())
        }
    }

    fn make_engine() -> u32 {
        set_hooks(Rc::new(NoHooks));
        og_host_begin_bundle();
        let game = og_game_game(Some(&encode_value(&WireValue::from(json!({ "seed": 1 })))));
        og_engine_create(game, &encode_value(&WireValue::Object(BTreeMap::new()))).unwrap()
    }

    #[test]
    fn server_answer_too_large_journals_synthesized_error_with_request_id() {
        let engine = make_engine();
        let req = og_server_query(engine, "inventory.get".into(), None).unwrap();
        let taken = og_server_take(engine);
        assert_eq!(taken.len(), 1);
        assert_eq!(taken[0].request, req);

        // Oversized answer (> MAX_ANSWER) even with non-decodable trailing bytes:
        // must synthesize too_large AND journal the exact synthesized ServerHostAnswer
        // with PlatformHanded.request == req.
        let oversized = vec![0xFFu8; MAX_ANSWER + 17];
        assert!(og_server_answer(engine, req, &oversized));

        assert!(og_engine_advance(engine, 1).ok);
        let res = og_server_result(engine, req).unwrap();
        assert!(!res.ok);
        let err = res.error.expect("too_large error");
        assert_eq!(err.code, "too_large");
        assert!(!err.retryable);

        let journal = og_platform_journal(engine);
        let entry = journal
            .iter()
            .find(|e| e.kind == "server_answer")
            .expect("server_answer entry must be journaled for too_large");
        assert_eq!(entry.request, req);
        let WireValue::Object(ref map) = entry.value else {
            panic!("expected object value, got {:?}", entry.value);
        };
        assert_eq!(map.get("ok"), Some(&WireValue::Bool(false)));
        let Some(WireValue::Object(emap)) = map.get("error") else {
            panic!("expected error object, got {:?}", map.get("error"));
        };
        assert_eq!(
            emap.get("code"),
            Some(&WireValue::String("too_large".into()))
        );
        assert_eq!(emap.get("retryable"), Some(&WireValue::Bool(false)));

        og_engine_destroy(engine);
    }

    #[test]
    fn server_host_answer_and_notice_journal_lossless_wire_values() {
        let engine = make_engine();
        let info = ServerHostInfo {
            host: "http".into(),
            connected: true,
            player: "p-1".into(),
            name: "Alice".into(),
        };
        og_server_set_host(engine, &encode_value(&info));

        let req = og_server_mutate(engine, "chest.open".into(), None).unwrap();
        let _ = og_server_take(engine);

        let mut payload = BTreeMap::new();
        payload.insert("bin".into(), WireValue::U8(vec![7, 8, 9]));
        payload.insert("neg_zero".into(), WireValue::Number(-0.0));
        let ans = ServerHostAnswer {
            ok: Some(true),
            data: WireValue::Object(payload.clone()),
            error: None,
            time: Some(1_700_000_001_000.0),
        };
        assert!(og_server_answer(engine, req, &encode_value(&ans)));

        let notice = ServerHostNotice {
            name: "drop".into(),
            data: WireValue::Object(payload),
            time: Some(1_700_000_002_000.0),
        };
        assert!(og_server_notify(engine, &encode_value(&notice)));

        let journal = og_platform_journal(engine);
        let sh = journal
            .iter()
            .find(|e| e.kind == "server_host")
            .expect("server_host");
        assert_eq!(sh.request, 0);
        let sa = journal
            .iter()
            .find(|e| e.kind == "server_answer")
            .expect("server_answer");
        assert_eq!(sa.request, req);
        let WireValue::Object(ref sa_map) = sa.value else {
            panic!("expected object");
        };
        let Some(WireValue::Object(data_map)) = sa_map.get("data") else {
            panic!("expected data object");
        };
        assert_eq!(data_map.get("bin"), Some(&WireValue::U8(vec![7, 8, 9])));
        match data_map.get("neg_zero") {
            Some(WireValue::Number(n)) => assert!(*n == 0.0 && n.is_sign_negative()),
            other => panic!("expected -0.0, got {other:?}"),
        }

        let sn = journal
            .iter()
            .find(|e| e.kind == "server_notice")
            .expect("server_notice");
        assert_eq!(sn.request, 0);
        let WireValue::Object(ref sn_map) = sn.value else {
            panic!("expected object");
        };
        let Some(WireValue::Object(ndata)) = sn_map.get("data") else {
            panic!("expected notice data object");
        };
        assert_eq!(ndata.get("bin"), Some(&WireValue::U8(vec![7, 8, 9])));

        og_engine_destroy(engine);
    }
}
