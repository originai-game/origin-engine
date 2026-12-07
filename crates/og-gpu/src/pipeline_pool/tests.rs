use super::*;
use std::sync::Barrier;

#[test]
fn concurrent_waits_on_in_flight_ticket_compile_exactly_once() {
    let (pool, guard) = PipelinePool::new(2);
    let compiles = Arc::new(AtomicU32::new(0));
    let started = Arc::new(Barrier::new(2));
    let release = Arc::new(Barrier::new(2));

    let c = Arc::clone(&compiles);
    let s = Arc::clone(&started);
    let r = Arc::clone(&release);
    let ticket = pool.submit_fn(Priority::Frame, move || {
        c.fetch_add(1, Ordering::SeqCst);
        s.wait();
        r.wait();
        42u32
    });

    // Wait until worker is actively inside the compile closure.
    started.wait();
    assert_eq!(ticket.state(), CompileState::Compiling);

    let t1 = ticket.clone();
    let t2 = ticket.clone();
    let w1 = std::thread::spawn(move || *t1.wait());
    let w2 = std::thread::spawn(move || *t2.wait());

    release.wait();
    assert_eq!(w1.join().unwrap(), 42);
    assert_eq!(w2.join().unwrap(), 42);
    assert_eq!(*ticket.wait(), 42);
    // Zero duplicate compiles under concurrent wait()!
    assert_eq!(compiles.load(Ordering::SeqCst), 1);

    guard.shutdown();
}

#[test]
fn shutdown_guard_cancels_queued_jobs_and_joins_workers_cleanly() {
    let (pool, guard) = PipelinePool::new(2);
    let ran = Arc::new(AtomicU32::new(0));
    let mut tickets = Vec::new();
    for _ in 0..8 {
        let r = Arc::clone(&ran);
        // Held background jobs should be cancelled without running on shutdown.
        tickets.push(pool.submit_fn(Priority::Background, move || {
            r.fetch_add(1, Ordering::SeqCst);
        }));
    }
    // Explicitly drop tickets before shutdown, then shut down pool cleanly.
    drop(tickets);
    guard.shutdown();
    assert_eq!(ran.load(Ordering::SeqCst), 0);
}

#[test]
fn waiting_on_held_background_job_promotes_and_completes_once() {
    let (pool, guard) = PipelinePool::new(1);
    let ran = Arc::new(AtomicU32::new(0));
    let r = Arc::clone(&ran);
    let ticket = pool.submit_fn(Priority::Background, move || {
        r.fetch_add(1, Ordering::SeqCst);
        99u32
    });
    assert_eq!(ticket.state(), CompileState::Queued);
    assert_eq!(*ticket.wait(), 99);
    assert_eq!(ticket.state(), CompileState::Ready);
    assert_eq!(ran.load(Ordering::SeqCst), 1);
    guard.shutdown();
}

#[test]
fn background_jobs_submitted_after_release_run_without_stalling() {
    let (pool, guard) = PipelinePool::new(1);
    pool.release_background();

    let ticket = pool.submit_fn(Priority::Background, || 77u32);
    let mut got = None;
    for _ in 0..200 {
        if let Some(&v) = ticket.try_get() {
            got = Some(v);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(got, Some(77));
    assert_eq!(ticket.state(), CompileState::Ready);
    guard.shutdown();
}
