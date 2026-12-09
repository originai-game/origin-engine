//! The IDL's `platform` module: calls game code makes
//! by method name, answered by the host. A call is queued with a request
//! number; the host takes the queue (`og_platform_take`), answers each call
//! (`og_platform_answer`: the web shell through the Player, the native host
//! from its local JSON store), and the answers are applied by the
//! `og.platform` system at the start of the next tick, which sends
//! `og.PlatformAnswered`. Every call and answer stays in the engine's log
//! for `og.platform.result` and the probe's `dump_platform`.
//!
//! Time: the host tells the engine its wall clock (UTC ms) when it attaches
//! and with every answer (`time`); `og.platform.now` is the last of those,
//! moved on by the ticks since, so game code reads a wall clock only as
//! host input, which a replay with the same answers repeats.

use crate::engine::{engine, running};
use crate::host::wire::{
    PlatformError, PlatformHanded, PlatformHostNotice, PlatformInfo, PlatformNoticeData,
    PlatformResult, WireValue,
};
use og_core::IdMap;
use og_core::Reflect;
use og_ecs::{SystemDesc, World};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

mod services;
pub(crate) use services::{GRANTS, enable_grants};
pub use services::{
    og_platform_achievement_progress, og_platform_achievement_unlock, og_platform_achievements,
    og_platform_ad_ready, og_platform_consume, og_platform_entitlements, og_platform_friends,
    og_platform_grant, og_platform_granted, og_platform_invite_send, og_platform_invites,
    og_platform_player, og_platform_products, og_platform_purchase, og_platform_share,
    og_platform_show_ad, og_platform_supports,
};

mod calls;
mod host_side;
mod results;
mod slots;
mod system;
mod time;

pub use calls::*;
pub use host_side::*;
pub use results::*;
pub use slots::*;
pub(crate) use system::*;
pub use time::*;

/// The system's name in the schedule (before the game's systems).
pub const PLATFORM_SYSTEM: &str = "og.platform";

/// `og.PlatformAnswered`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "og.PlatformAnswered")]
pub struct PlatformAnswered {
    pub request: u32,
    pub ok: bool,
}

/// `og.PlatformChunk`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "og.PlatformChunk")]
pub struct PlatformChunk {
    pub request: u32,
    pub seq: u32,
    pub done: bool,
}

/// The most calls kept in the log (the oldest answered ones go first).
const MAX_LOG: usize = 512;
/// The most calls waiting for an answer: a call past it is refused, so
/// unanswered calls (which the log cannot drop) stay under [`MAX_LOG`].
const MAX_PENDING: usize = 256;
/// The largest stored value, encoded.
const MAX_VALUE: usize = 64 * 1024;
/// The largest answer or streaming chunk a host may give, encoded (1 MiB).
const MAX_ANSWER: usize = 1024 * 1024;
/// The streaming chunks kept for og.platform.chunkData: the latest to
/// arrive, and every one announced in this tick or the last whatever their
/// number.
const MAX_CHUNKS: usize = 512;

const RETRYABLE: &[&str] = &[
    "offline",
    "timeout",
    "unavailable",
    "rate_limited",
    "no_fill",
];

/// `og.PlatformNotice`'s name: a lazy record (crate::engine::lazy), registered when
/// a game first names it.
pub const NOTICE: &str = "og.PlatformNotice";
/// og.PlatformAnswered's name.
const ANSWERED: &str = "og.PlatformAnswered";
/// og.PlatformChunk's name.
const CHUNK: &str = "og.PlatformChunk";
/// The notices kept for og.platform.notice.
const KEEP_NOTICES: usize = 256;
/// Whether `event` is og.platform's own: an answer, chunk or notice, which a
/// system that writes shared state in a lockstep session never hears
/// ([`withheld`]).
pub(crate) fn is_platform_event(event: &str) -> bool {
    event == ANSWERED
        || event == CHUNK
        || event == NOTICE
        || event == crate::host::server::ANSWERED
        || event == crate::host::server::NOTICE
}

/// Authoritative list of valid `og.platform.journal` entry kinds.
pub(crate) const JOURNAL_KINDS: &[&str] = &[
    "host",
    "answer",
    "chunk",
    "notice",
    "shared",
    "server_host",
    "server_answer",
    "server_notice",
];

pub(super) fn wobj(pairs: impl IntoIterator<Item = (&'static str, WireValue)>) -> WireValue {
    WireValue::Object(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub(super) fn wfield<'a>(v: &'a WireValue, key: &str) -> Option<&'a WireValue> {
    match v {
        WireValue::Object(map) => map.get(key),
        _ => None,
    }
}

pub(super) fn wstr<'a>(v: &'a WireValue, key: &str) -> Option<&'a str> {
    match wfield(v, key) {
        Some(WireValue::String(s)) => Some(s.as_str()),
        _ => None,
    }
}

pub(super) fn wu64(v: &WireValue, key: &str) -> Option<u64> {
    match wfield(v, key) {
        Some(WireValue::Number(n)) if n.is_finite() && *n >= 0.0 && n.fract() == 0.0 => {
            Some(*n as u64)
        }
        _ => None,
    }
}

/// One notice the host sent (og_platform_notify).
struct Notice {
    kind: String,
    data: WireValue,
    time: f64,
    /// The tick it was applied at.
    tick: u64,
}

#[derive(Clone)]
pub(super) struct Answer {
    pub(super) ok: bool,
    pub(super) data: WireValue,
    pub(super) error: Option<PlatformError>,
    pub(super) time: f64,
    pub(super) clock: Option<String>,
    pub(super) tick: u64,
}

struct Record {
    method: String,
    args: WireValue,
    tick: u64,
    answer: Option<Answer>,
    /// Fire and forget (telemetry): never answered.
    oneway: bool,
    /// A slot call (saveSlot, loadSlot): answered by the engine when its
    /// store calls are, never sent to the host.
    internal: bool,
}

/// A slot call in progress: the store calls it made and what they answered.
struct SlotCall {
    slot: String,
    stage: Stage,
}

enum Stage {
    /// Both: the manifest's store.get is in flight.
    Manifest(SlotOp),
    /// saveSlot: the parts' store.set calls left, then the manifest to write.
    Parts {
        left: BTreeSet<u32>,
        manifest: WireValue,
        revision: u64,
    },
    /// saveSlot: the manifest's store.set.
    Write { parts: usize, bytes: usize },
    /// loadSlot: the parts' store.get calls, in order, and their texts.
    Read {
        parts: Vec<u32>,
        got: IdMap<u32, String>,
        manifest: WireValue,
        revision: u64,
    },
}

enum SlotOp {
    Save { text: String, meta: WireValue },
    Load { meta_only: bool },
}

/// One streaming chunk handed by the host (`og_platform_chunk`).
pub(super) struct IncomingChunk {
    pub(super) request: u32,
    pub(super) seq: u32,
    pub(super) data: WireValue,
    pub(super) done: bool,
}

pub(crate) struct Platform {
    /// The last request number a game's call took.
    next: u32,
    /// The last number a slot call's own store call took ([`Call::Store`]).
    inner: u32,
    outbox: Vec<u32>,
    inbox: Vec<(u32, Answer)>,
    chunks_in: Vec<IncomingChunk>,
    /// The chunks applied, by request and sequence number, each with the
    /// tick its og.PlatformChunk was sent at (the last [`MAX_CHUNKS`]).
    chunks: BTreeMap<(u32, u32), (u64, WireValue)>,
    log: IdMap<u32, Record>,
    host: Option<String>,
    capabilities: Vec<String>,
    /// PlatformInfo.clock: whose time `now` reads.
    clock: Option<String>,
    /// The host's last time (UTC ms) and the tick it held at: `now` moves
    /// it on by the ticks since. Set when the host attaches and by every
    /// answer that carries a time, at the tick's start the answer is applied.
    base: Option<(f64, u64)>,
    /// Slot calls in progress by request, and the store calls each made.
    slots: IdMap<u32, SlotCall>,
    sub: IdMap<u32, u32>,
    /// Notices sent since the last tick, applied at the next tick's start.
    notices_in: Vec<PlatformHostNotice>,
    /// Applied notices by number (the last [`KEEP_NOTICES`]).
    notices: BTreeMap<u32, Notice>,
    next_notice: u32,
    /// Requests whose answers/chunks were explicitly committed across lockstep peers.
    committed_in_lockstep: BTreeSet<u32>,
    /// Whether the journal is kept (a development build: yes; a publish
    /// build: once the game asks, og.platform.setJournalEnabled).
    journal_enabled: bool,
    /// og.platform.journal: everything the host handed while it was kept,
    /// with the tick it was handed at. A replay hands it back, so it is
    /// whole or it is off.
    journal: Vec<PlatformHanded>,
}

impl Default for Platform {
    fn default() -> Self {
        Self {
            next: 0,
            inner: 0,
            outbox: Vec::new(),
            inbox: Vec::new(),
            chunks_in: Vec::new(),
            chunks: BTreeMap::new(),
            log: IdMap::new(),
            host: None,
            capabilities: Vec::new(),
            clock: None,
            base: None,
            slots: IdMap::new(),
            sub: IdMap::new(),
            notices_in: Vec::new(),
            notices: BTreeMap::new(),
            next_notice: 0,
            committed_in_lockstep: BTreeSet::new(),
            journal_enabled: !cfg!(feature = "publish"),
            journal: Vec::new(),
        }
    }
}

impl Platform {
    /// Journals what the host handed at `tick` (og.platform.journal).
    fn handed(&mut self, tick: u64, kind: &str, request: u32, value: &WireValue) {
        assert!(
            JOURNAL_KINDS.contains(&kind),
            "unknown og.platform.journal kind '{kind}'"
        );
        if !self.journal_enabled {
            return;
        }
        self.journal.push(PlatformHanded {
            tick: tick as f64,
            kind: kind.into(),
            request,
            value: value.clone(),
        });
    }
}

/// Journals what another module's host handed at `tick` (og.platform.journal:
/// one journal of host input across platform, shared, and server hosts).
pub(crate) fn journal_handed(engine: u32, tick: u64, kind: &str, request: u32, value: &WireValue) {
    assert!(
        JOURNAL_KINDS.contains(&kind),
        "unknown og.platform.journal kind '{kind}'"
    );
    with(engine, |p| p.handed(tick, kind, request, value));
}

/// og.platform on one engine: its calls, answers and notices.
pub(crate) type ModuleState = RefCell<Platform>;

fn with<T>(engine: u32, f: impl FnOnce(&mut Platform) -> T) -> T {
    match crate::engine::engine(engine) {
        Ok(eng) => f(&mut eng.modules.platform.borrow_mut()),
        // An engine that is gone, or not made yet, has none: a fresh one.
        Err(_) => f(&mut Platform::default()),
    }
}

/// The tick a call is made at: the running system's, or the world's.
pub(crate) fn tick_now(world: u32) -> Result<u64, String> {
    if let Some(f) = running(world) {
        // SAFETY: the frame is published while its system runs.
        return Ok(unsafe { f.ctx() }.time().tick);
    }
    Ok(engine(world)?.world_ref()?.time().tick)
}

fn call(world: u32, method: &str, args: WireValue, oneway: bool) -> Result<u32, String> {
    let tick = tick_now(world)?;
    with(world, |p| issue(p, method, args, tick, oneway, Call::Game))
}

/// Who makes a call, and so which number it takes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Call {
    /// The game's: the next request number, sent to the host.
    Game,
    /// The game's slot call: the next request number, answered by the
    /// engine from the store calls it makes, never sent.
    Slot,
    /// A store call a slot call makes: sent to the host under a number
    /// from [`INNER`] up, so the game's numbers are one per call it makes,
    /// whatever the store holds.
    Store,
}

/// The first number of a slot call's store calls: past every number a
/// game's call takes.
const INNER: u32 = 1 << 31;

/// Logs a call and queues it for the host (a slot call is the engine's to
/// answer and is not sent).
fn issue(
    p: &mut Platform,
    method: &str,
    args: WireValue,
    tick: u64,
    oneway: bool,
    call: Call,
) -> Result<u32, String> {
    if !oneway {
        let waiting = p
            .log
            .values()
            .filter(|r| r.answer.is_none() && !r.oneway)
            .count();
        if waiting >= MAX_PENDING {
            return Err(format!(
                "{method}: {waiting} platform calls are waiting for the host's answers; at most {MAX_PENDING} wait at once"
            ));
        }
    }
    let id = if call == Call::Store {
        p.inner = INNER | p.inner.wrapping_add(1);
        p.inner
    } else {
        p.next = (p.next.wrapping_add(1) & !INNER).max(1);
        p.next
    };
    let internal = call == Call::Slot;
    p.log.insert(
        id,
        Record {
            method: method.to_string(),
            args,
            tick,
            answer: None,
            oneway,
            internal,
        },
    );
    if !internal {
        p.outbox.push(id);
    }
    if p.log.len() > MAX_LOG {
        let old: Vec<u32> = p
            .log
            .iter()
            .filter(|(_, r)| r.answer.is_some() || r.oneway)
            .map(|(k, _)| *k)
            .take(p.log.len() - MAX_LOG)
            .collect();
        for k in old {
            p.log.remove(&k);
        }
        // A one-way call dropped before the host took it is not sent.
        let log = &p.log;
        p.outbox.retain(|id| log.contains_key(id));
    }
    Ok(id)
}

pub(crate) fn request(world: u32, method: &str, args: WireValue) -> Result<u32, String> {
    call(world, method, args, false)
}

// ── the system and the probe ─────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::wire::{
        LoadSlotDesc, PlatformHostAnswer, PlatformHostNotice, PlatformNoticeKind, SaveSlotDesc,
        StoreSetDesc, encode_value,
    };
    use crate::{
        Dispatch, Fetch, Hooks, og_engine_advance, og_engine_create, og_engine_destroy,
        og_game_game, og_host_begin_bundle, og_shared_deliver, set_hooks,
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

    fn sample_wire() -> WireValue {
        wobj([
            ("bytes", WireValue::U8(vec![0, 1, 127, 255])),
            ("floats", WireValue::F32(vec![1.5, -2.25])),
            ("neg_zero", WireValue::Number(-0.0)),
            ("nan", WireValue::Number(f64::NAN)),
            ("inf", WireValue::Number(f64::INFINITY)),
            ("neg_inf", WireValue::Number(f64::NEG_INFINITY)),
        ])
    }

    fn assert_sample_wire(v: &WireValue) {
        let WireValue::Object(map) = v else {
            panic!("expected WireValue::Object, got {v:?}");
        };
        assert_eq!(map.get("bytes"), Some(&WireValue::U8(vec![0, 1, 127, 255])));
        assert_eq!(map.get("floats"), Some(&WireValue::F32(vec![1.5, -2.25])));
        match map.get("neg_zero") {
            Some(WireValue::Number(n)) => assert!(*n == 0.0 && n.is_sign_negative()),
            other => panic!("expected -0.0, got {other:?}"),
        }
        match map.get("nan") {
            Some(WireValue::Number(n)) => assert!(n.is_nan()),
            other => panic!("expected NaN, got {other:?}"),
        }
        assert_eq!(map.get("inf"), Some(&WireValue::Number(f64::INFINITY)));
        assert_eq!(
            map.get("neg_inf"),
            Some(&WireValue::Number(f64::NEG_INFINITY))
        );
    }

    #[test]
    fn platform_store_answer_notice_and_slot_preserve_wire_value_losslessly() {
        let engine = make_engine();

        // 1. store.set call args preserve lossless WireValue through og_platform_take.
        let set_desc = StoreSetDesc {
            key: "blob".into(),
            value: sample_wire(),
            revision: 0,
            create: false,
        };
        let req = og_platform_store_set(engine, Some(&encode_value(&set_desc))).unwrap();
        let taken = og_platform_take(engine);
        assert_eq!(taken.len(), 1);
        assert_eq!(taken[0].request, req);
        assert_sample_wire(wfield(&taken[0].args, "value").unwrap());

        // 2. Host answer preserves lossless WireValue through result AND journal.
        let host_answer = PlatformHostAnswer {
            ok: Some(true),
            data: sample_wire(),
            error: None,
            time: Some(1_700_000_000_000.0),
            clock: Some("local".into()),
        };
        assert!(og_platform_answer(engine, req, &encode_value(&host_answer)));

        // 3. Host notice preserves lossless WireValue through notice AND journal.
        let host_notice = PlatformHostNotice {
            kind: Some(PlatformNoticeKind::Host),
            data: sample_wire(),
            time: Some(1_700_000_000_100.0),
            clock: None,
        };
        assert!(og_platform_notify(engine, &encode_value(&host_notice)));

        // Advance one tick so answer & notice apply.
        assert!(og_engine_advance(engine, 1).ok);

        let res = og_platform_result(engine, req).unwrap();
        assert!(res.ok);
        assert_sample_wire(&res.data);

        let notice = og_platform_notice(engine, 1).unwrap();
        assert_eq!(notice.kind, "host");
        assert_sample_wire(&notice.data);

        // Verify journal entries kept lossless WireValue as well.
        let journal = og_platform_journal(engine);
        let ans_entry = journal
            .iter()
            .find(|e| e.kind == "answer" && e.request == req)
            .expect("answer entry in journal");
        assert_sample_wire(wfield(&ans_entry.value, "data").unwrap());
        let notice_entry = journal
            .iter()
            .find(|e| e.kind == "notice")
            .expect("notice entry in journal");
        assert_sample_wire(wfield(&notice_entry.value, "data").unwrap());

        // 4. saveSlot meta preserves lossless WireValue in the written manifest.
        let slot_desc = SaveSlotDesc {
            slot: "slot1".into(),
            text: "hello-save".into(),
            meta: sample_wire(),
        };
        let slot_req = og_platform_save_slot(engine, Some(&encode_value(&slot_desc))).unwrap();
        let manifest_get = og_platform_take(engine);
        assert_eq!(manifest_get.len(), 1);
        assert_eq!(manifest_get[0].method, "store.get");
        // Empty slot manifest.
        let empty_get = PlatformHostAnswer {
            ok: Some(true),
            data: wobj([
                ("key", WireValue::String("slot1".into())),
                ("value", WireValue::Null),
                ("revision", WireValue::Number(0.0)),
            ]),
            error: None,
            time: None,
            clock: None,
        };
        assert!(og_platform_answer(
            engine,
            manifest_get[0].request,
            &encode_value(&empty_get)
        ));
        assert!(og_engine_advance(engine, 1).ok);
        let part_writes = og_platform_take(engine);
        assert_eq!(part_writes.len(), 1);
        let part_ok = PlatformHostAnswer {
            ok: Some(true),
            data: wobj([("revision", WireValue::Number(1.0))]),
            error: None,
            time: None,
            clock: None,
        };
        assert!(og_platform_answer(
            engine,
            part_writes[0].request,
            &encode_value(&part_ok)
        ));
        assert!(og_engine_advance(engine, 1).ok);
        let manifest_write = og_platform_take(engine);
        assert_eq!(manifest_write.len(), 1);
        assert_eq!(manifest_write[0].method, "store.set");
        let manifest_val = wfield(&manifest_write[0].args, "value").unwrap();
        assert_sample_wire(wfield(manifest_val, "meta").unwrap());
        let _ = slot_req;

        og_engine_destroy(engine);
    }

    /// A loadSlot is one request whatever the store holds: the game's next
    /// call takes the next number after a slot never saved and after one
    /// of two parts alike.
    #[test]
    fn a_slot_call_takes_one_request_number_whatever_the_store_holds() {
        let next_after = |manifest: WireValue| {
            let engine = make_engine();
            let desc = LoadSlotDesc {
                slot: "run".into(),
                meta_only: false,
            };
            let slot = og_platform_load_slot(engine, Some(&encode_value(&desc))).unwrap();
            let get = og_platform_take(engine);
            let answer = PlatformHostAnswer {
                ok: Some(true),
                data: wobj([
                    ("key", WireValue::String("run".into())),
                    ("value", manifest),
                    ("revision", WireValue::Number(3.0)),
                ]),
                error: None,
                time: None,
                clock: None,
            };
            assert!(og_platform_answer(
                engine,
                get[0].request,
                &encode_value(&answer)
            ));
            assert!(og_engine_advance(engine, 1).ok);
            let parts = og_platform_take(engine).len();
            let set = StoreSetDesc {
                key: "other".into(),
                value: WireValue::Null,
                revision: 0,
                create: false,
            };
            let next = og_platform_store_set(engine, Some(&encode_value(&set))).unwrap();
            og_engine_destroy(engine);
            (slot, parts, next)
        };
        let never = next_after(WireValue::Null);
        let two = next_after(wobj([
            (slots::MANIFEST, WireValue::Number(1.0)),
            ("bank", WireValue::String("a".into())),
            ("parts", WireValue::Number(2.0)),
            ("bytes", WireValue::Number(10.0)),
            ("hash", WireValue::String("0".into())),
            ("meta", WireValue::Null),
        ]));
        assert_eq!((never.1, two.1), (0, 2), "the parts read");
        assert_eq!(never.0, two.0);
        assert_eq!(
            never.2,
            never.0 + 1,
            "the game's next call takes the next number"
        );
        assert_eq!(two.2, never.2, "whatever the store held");
    }

    #[test]
    fn shared_deliver_strips_token_and_journals_lossless_u8() {
        let engine = make_engine();
        let open_ev = wobj([
            ("type", WireValue::String("open".into())),
            ("transport", WireValue::String("wt".into())),
            ("token", WireValue::String("secret-token".into())),
        ]);
        og_shared_deliver(engine, &encode_value(&open_ev)).unwrap();
        let msg_ev = wobj([
            ("type", WireValue::String("message".into())),
            ("bytes", WireValue::U8(vec![10, 20, 30])),
        ]);
        og_shared_deliver(engine, &encode_value(&msg_ev)).unwrap();

        let journal = og_platform_journal(engine);
        let shared: Vec<_> = journal.iter().filter(|e| e.kind == "shared").collect();
        assert_eq!(shared.len(), 2);
        assert_eq!(shared[0].request, 0);
        assert!(wfield(&shared[0].value, "token").is_none());
        assert_eq!(wstr(&shared[0].value, "type"), Some("open"));
        assert_eq!(
            wfield(&shared[1].value, "bytes"),
            Some(&WireValue::U8(vec![10, 20, 30]))
        );

        og_engine_destroy(engine);
    }

    #[test]
    fn a_streamed_call_hands_its_chunks_in_order_and_journals_them() {
        let engine = make_engine();
        let req = request(engine, "mind.complete", wobj([])).unwrap();
        assert_eq!(og_platform_take(engine).len(), 1);
        let chunk = |seq: u32, text: &str, done: bool| {
            encode_value(&wobj([
                ("seq", WireValue::Number(f64::from(seq))),
                ("data", WireValue::String(text.into())),
                ("done", WireValue::Bool(done)),
            ]))
        };
        assert!(og_platform_chunk(engine, req, &chunk(0, "Hel", false)));
        assert!(og_platform_chunk(engine, req, &chunk(1, "lo", true)));
        // No call is open under that number: refused.
        assert!(!og_platform_chunk(engine, req + 7, &chunk(0, "x", true)));
        // A chunk is the tick's: nothing to read before the next one begins.
        assert_eq!(og_platform_chunk_data(engine, req, 0), None);
        assert!(og_engine_advance(engine, 1).ok);
        assert_eq!(
            og_platform_chunk_data(engine, req, 0),
            Some(WireValue::String("Hel".into()))
        );
        assert_eq!(
            og_platform_chunk_data(engine, req, 1),
            Some(WireValue::String("lo".into()))
        );
        assert_eq!(og_platform_chunk_data(engine, req, 2), None);
        // Committing a request for the session's peers leaves it readable.
        og_platform_commit_lockstep(engine, req);
        assert!(og_platform_chunk_data(engine, req, 1).is_some());

        let chunks: Vec<_> = og_platform_journal(engine)
            .into_iter()
            .filter(|e| e.kind == "chunk")
            .collect();
        assert_eq!(chunks.len(), 2);
        assert!(chunks.iter().all(|e| e.request == req));
        // The journal is the game's to turn off: it then holds nothing.
        og_platform_set_journal_enabled(engine, false);
        assert!(og_platform_journal(engine).is_empty());
    }

    /// A chunk is there to read in the tick it is announced, and the journal
    /// holds everything handed. Ways this could fail: a store that drops by
    /// request number, so an old request's first chunk goes as it arrives
    /// behind a newer request's many; a journal that drops its oldest
    /// entries, which a replay then never hands back.
    #[test]
    fn an_announced_chunk_is_read_and_the_journal_keeps_everything_handed() {
        let engine = make_engine();
        let slow = request(engine, "mind.complete", wobj([])).unwrap();
        let fast = request(engine, "mind.complete", wobj([])).unwrap();
        assert!(slow < fast);
        let chunk = |seq: u32| {
            encode_value(&wobj([
                ("seq", WireValue::Number(f64::from(seq))),
                ("data", WireValue::Number(f64::from(seq))),
                ("done", WireValue::Bool(false)),
            ]))
        };
        // More in one tick than the store keeps: each is read that tick.
        let many = MAX_CHUNKS as u32 + 88;
        for seq in 0..many {
            assert!(og_platform_chunk(engine, fast, &chunk(seq)));
        }
        assert!(og_engine_advance(engine, 1).ok);
        for seq in [0, many - 1] {
            assert!(og_platform_chunk_data(engine, fast, seq).is_some());
        }
        // Ticks later the older request's first chunk comes: it is read,
        // and the ones that arrived first have gone to make room.
        assert!(og_engine_advance(engine, 2).ok);
        assert!(og_platform_chunk(engine, slow, &chunk(0)));
        assert!(og_engine_advance(engine, 1).ok);
        assert!(og_platform_chunk_data(engine, slow, 0).is_some());
        assert_eq!(og_platform_chunk_data(engine, fast, 0), None);
        assert!(og_platform_chunk_data(engine, fast, many - 1).is_some());

        let before = og_platform_journal(engine).len();
        assert!(before > many as usize);
        for _ in 0..5_000 {
            journal_handed(engine, 4, "shared", 0, &WireValue::Null);
        }
        let journal = og_platform_journal(engine);
        assert_eq!(journal.len(), before + 5_000);
        assert_eq!(
            (journal[0].kind.as_str(), journal[0].request),
            ("chunk", fast)
        );
        og_engine_destroy(engine);
    }

    #[test]
    #[should_panic(expected = "unknown og.platform.journal kind 'bogus'")]
    fn journal_handed_rejects_unknown_kind() {
        journal_handed(0, 0, "bogus", 0, &WireValue::Null);
    }
}
