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

/// A host that closes is told in time that a driver is still at a pipeline,
/// and what waits behind it is not begun.
#[test]
fn a_shutdown_does_not_wait_past_its_limit_for_a_compile() {
    let (pool, guard) = PipelinePool::new(1);
    let (begun, release) = (Arc::new(Barrier::new(2)), Arc::new(Barrier::new(2)));
    let (b, r) = (begun.clone(), release.clone());
    let _slow = pool.submit_fn(Priority::Frame, move || {
        b.wait();
        r.wait();
    });
    begun.wait();
    let ran = Arc::new(AtomicU32::new(0));
    let n = ran.clone();
    let _next = pool.submit_fn(Priority::Frame, move || n.fetch_add(1, Ordering::SeqCst));
    let limit = std::time::Duration::from_millis(20);
    assert!(!guard.shutdown_within(limit));
    release.wait();
    assert!(guard.shutdown_within(std::time::Duration::from_secs(60)));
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

#[test]
fn spare_jobs_run_behind_background_ones_asked_for_later() {
    let (pool, guard) = PipelinePool::new(1);
    let order = Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut kept = Vec::new();
    for (priority, name) in [(Priority::Spare, "spare"), (Priority::Background, "asked")] {
        let order = Arc::clone(&order);
        kept.push(pool.submit_fn(priority, move || order.lock().unwrap().push(name)));
    }
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(order.lock().unwrap().is_empty(), "ran before the release");
    pool.settle();
    assert_eq!(*order.lock().unwrap(), ["asked", "spare"]);
    guard.shutdown();
}

#[test]
fn dropping_original_ticket_does_not_cancel_or_deadlock_clone() {
    let (pool, guard) = PipelinePool::new(1);
    let ran = Arc::new(AtomicU32::new(0));
    let r = Arc::clone(&ran);
    let original = pool.submit_fn(Priority::Background, move || {
        r.fetch_add(1, Ordering::SeqCst);
        123u32
    });
    let clone = original.clone();
    // Dropping the original while still queued must keep the job alive for `clone`.
    drop(original);
    assert_eq!(*clone.wait(), 123);
    assert_eq!(ran.load(Ordering::SeqCst), 1);
    guard.shutdown();
}

#[test]
fn dropping_last_owner_cancels_queued_job_without_running() {
    let (pool, guard) = PipelinePool::new(1);
    let ran = Arc::new(AtomicU32::new(0));
    let r = Arc::clone(&ran);
    let t1 = pool.submit_fn(Priority::Background, move || {
        r.fetch_add(1, Ordering::SeqCst);
        5u32
    });
    let t2 = t1.clone();
    drop(t1);
    drop(t2);
    pool.settle();
    assert_eq!(ran.load(Ordering::SeqCst), 0);
    guard.shutdown();
}

#[test]
fn shutdown_resolves_drained_jobs_so_waiter_wakes_without_hanging() {
    let (pool, guard) = PipelinePool::new(1);
    let started = Arc::new(std::sync::Barrier::new(2));
    let release = Arc::new(std::sync::Barrier::new(2));
    let s = Arc::clone(&started);
    let r = Arc::clone(&release);
    // Occupy the single worker so `ticket` stays queued even after `wait()` promotes it.
    let _blocker = pool.submit_fn(Priority::Frame, move || {
        s.wait();
        r.wait();
    });
    started.wait();

    let ticket = pool.submit_fn(Priority::Background, || 7u32);
    let waiter = std::thread::spawn(move || {
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| *ticket.wait()));
        assert!(res.is_err());
    });
    std::thread::sleep(std::time::Duration::from_millis(20));

    let shutdown = std::thread::spawn(move || guard.shutdown());
    // `shutdown()` drains queued jobs before joining workers, waking `waiter` immediately.
    waiter.join().expect("waiter must wake on shutdown");
    release.wait();
    shutdown
        .join()
        .expect("shutdown must finish once blocker returns");
}

#[test]
fn ticket_slot_forwarding_resolves_non_blockingly_on_single_worker() {
    let (pool, guard) = PipelinePool::new(1);
    let upstream = pool.submit_fn(Priority::Background, || 456u32);
    let outer_slot = ticket::TicketSlot::new(CompileState::Compiling);
    ticket::TicketSlot::attach_upstream(&outer_slot, upstream.clone());
    // Dropping the original handle must not cancel upstream while outer holds it.
    drop(upstream);
    outer_slot.promote_upstream(true);
    assert_eq!(*outer_slot.wait_resolved(), 456);
    guard.shutdown();
}
