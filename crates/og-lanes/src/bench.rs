//! Host and worker spans share the Node monotonic clock. Drain once per
//! frame so the measured pool tasks never contend on an output lock.
use std::cell::RefCell;
use std::sync::OnceLock;

pub static CLOCK: OnceLock<fn() -> f64> = OnceLock::new();
thread_local! {
    static SPANS: RefCell<Vec<(&'static str, f64, f64, Option<f64>)>> = const { RefCell::new(Vec::new()) };
    static DETAILS: RefCell<Vec<(String, f64, f64)>> = const { RefCell::new(Vec::new()) };
}

pub fn detail(name: String, start: f64, end: f64) {
    DETAILS.with_borrow_mut(|v| v.push((name, start, end)));
}

pub fn now() -> f64 {
    CLOCK.get().map_or(0.0, |clock| clock())
}

pub fn span(name: &'static str, start: f64, end: f64) {
    SPANS.with_borrow_mut(|v| v.push((name, start, end, None)));
}

pub fn stage(name: &'static str, start: f64, end: f64, cpu: f64) {
    SPANS.with_borrow_mut(|v| v.push((name, start, end, Some(cpu))));
}

pub fn flush(tick: u64, thread: &str) {
    use std::fmt::Write;
    SPANS.with_borrow_mut(|v| {
        if matches!(tick, 1035..=1227 | 1339..=1503) {
            let mut log = String::new();
            for &(name, a, b, cpu) in v.iter() {
                write!(log, "@span {tick} {thread} {a:.5} {b:.5} ").unwrap();
                if let Some(ms) = cpu {
                    write!(log, "{ms:.5}|").unwrap();
                }
                writeln!(log, "{name}").unwrap();
            }
            DETAILS.with_borrow(|details| {
                for (name, a, b) in details {
                    writeln!(log, "@span {tick} {thread} {a:.5} {b:.5} {name}").unwrap();
                }
            });
            eprint!("{log}");
        }
        DETAILS.with_borrow_mut(Vec::clear);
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
