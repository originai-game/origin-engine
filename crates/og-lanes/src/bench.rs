//! Host and worker spans share the Node monotonic clock. Drain once per
//! frame so the measured pool tasks never contend on an output lock.
use std::cell::RefCell;
use std::sync::OnceLock;

pub static CLOCK: OnceLock<fn() -> f64> = OnceLock::new();
thread_local! {
    static SPANS: RefCell<Vec<(&'static str, f64, f64)>> = const { RefCell::new(Vec::new()) };
}

pub fn now() -> f64 {
    CLOCK.get().map_or(0.0, |clock| clock())
}

pub fn span(name: &'static str, start: f64, end: f64) {
    SPANS.with_borrow_mut(|v| v.push((name, start, end)));
}

pub fn flush(tick: u64, thread: &str) {
    use std::fmt::Write;
    SPANS.with_borrow_mut(|v| {
        if matches!(tick, 1035..=1227 | 1339..=1503) {
            let mut log = String::new();
            for &(name, a, b) in v.iter() {
                writeln!(log, "@span {tick} {thread} {a:.5} {b:.5} {name}").unwrap();
            }
            eprint!("{log}");
        }
        v.clear();
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn install<T: Send>(pool: &rayon::ThreadPool, f: impl FnOnce() -> T + Send) -> T {
    if rayon::current_thread_index().is_some() || CLOCK.get().is_none() {
        return pool.install(f);
    }
    let sent = now();
    let (began, result) = pool.install(|| (now(), f()));
    span("lane_queue", sent, began);
    span("lane_work", began, now());
    result
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn render_pool() -> Option<&'static (Option<rayon::ThreadPool>, crate::PoolState)> {
    use std::sync::LazyLock;
    static SEPARATE: LazyLock<bool> =
        LazyLock::new(|| std::env::var_os("OG_BENCH_SEPARATE").is_some());
    static RENDER: OnceLock<(Option<rayon::ThreadPool>, crate::PoolState)> = OnceLock::new();
    if !*SEPARATE
        || !std::thread::current()
            .name()
            .is_some_and(|n| n == "og-render" || n.starts_with("og-private-"))
    {
        return None;
    }
    Some(RENDER.get_or_init(|| {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(4)
            .thread_name(|i| format!("og-private-{i}"))
            .build()
            .unwrap();
        (
            Some(pool),
            crate::PoolState::Ready {
                threads: 4,
                pool: "native",
            },
        )
    }))
}
