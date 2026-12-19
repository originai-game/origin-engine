//! Explicit thread-pool lifecycle state machine for `og-lanes` v2.
//!
//! Replaces implicit `READY == 0` booleans so premature serial work or failed
//! worker initialization transitions explicitly to [`PoolState::Disabled`] with
//! a diagnostic reason surfaced to `og-probe` (`dump_lanes`).

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

const TAG_UNINIT: u32 = 0;
const TAG_READY_NATIVE: u32 = 1;
const TAG_READY_WEB: u32 = 2;
const TAG_SLOW: u32 = 3;

const fn pack_fast(state: PoolState) -> Option<u32> {
    match state {
        PoolState::Uninitialized => Some(TAG_UNINIT),
        PoolState::Ready { threads, pool } if threads <= 0x00FF_FFFF => {
            if matches!(pool.as_bytes(), b"native") {
                Some((TAG_READY_NATIVE << 24) | threads)
            } else if matches!(pool.as_bytes(), b"web-workers") {
                Some((TAG_READY_WEB << 24) | threads)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Lifecycle state of a lanes thread pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoolState {
    /// Pool has not been initialized yet (e.g., before `og_lanes_ready` on WASM).
    Uninitialized,
    /// Pool is active and dispatching parallel work across `threads` workers.
    Ready { threads: u32, pool: &'static str },
    /// Pool is explicitly disabled with a human/agent-readable diagnostic reason.
    Disabled { reason: &'static str },
}

impl PoolState {
    #[inline]
    pub const fn is_ready(self) -> bool {
        matches!(self, Self::Ready { threads, .. } if threads > 1)
    }

    #[inline]
    pub const fn threads(self) -> u32 {
        match self {
            Self::Ready { threads, .. } if threads > 1 => threads,
            _ => 1,
        }
    }

    #[inline]
    pub const fn pool_name(self) -> &'static str {
        match self {
            Self::Ready { pool, .. } => pool,
            Self::Uninitialized | Self::Disabled { .. } => "none",
        }
    }

    #[inline]
    pub const fn why(self) -> &'static str {
        match self {
            Self::Uninitialized => "the Worker pool has not started",
            Self::Ready { threads, .. } if threads > 1 => "",
            Self::Ready { .. } => "one thread: the pool has no second thread",
            Self::Disabled { reason } => reason,
        }
    }

    /// Tuple projection `(threads, pool, why)` used by [`crate::report`].
    #[inline]
    pub const fn as_tuple(self) -> (u32, &'static str, &'static str) {
        (self.threads(), self.pool_name(), self.why())
    }
}

/// Synchronized cell holding a [`PoolState`] with lock-free atomic reads on the
/// hot path (`Uninitialized` / `Ready`) and explicit transition validation.
pub struct PoolStateCell {
    fast: AtomicU32,
    slow: Mutex<PoolState>,
}

impl PoolStateCell {
    pub const fn new(initial: PoolState) -> Self {
        let word = match pack_fast(initial) {
            Some(w) => w,
            None => TAG_SLOW << 24,
        };
        Self {
            fast: AtomicU32::new(word),
            slow: Mutex::new(initial),
        }
    }

    #[inline]
    pub fn get(&self) -> PoolState {
        let w = self.fast.load(Ordering::Acquire);
        match w >> 24 {
            TAG_UNINIT => PoolState::Uninitialized,
            TAG_READY_NATIVE => PoolState::Ready {
                threads: w & 0x00FF_FFFF,
                pool: "native",
            },
            TAG_READY_WEB => PoolState::Ready {
                threads: w & 0x00FF_FFFF,
                pool: "web-workers",
            },
            _ => *self.slow.lock().unwrap_or_else(|e| e.into_inner()),
        }
    }

    pub fn set(&self, next: PoolState) {
        let mut guard = self.slow.lock().unwrap_or_else(|e| e.into_inner());
        *guard = next;
        let word = pack_fast(next).unwrap_or(TAG_SLOW << 24);
        self.fast.store(word, Ordering::Release);
    }

    /// Transitions from `Uninitialized` (or `Disabled`) to `Ready` or `Disabled`
    /// given the worker count and whether the engine thread already joined a
    /// serial rayon pool.
    pub fn resolve_ready(
        &self,
        threads: u32,
        pool: &'static str,
        already_in_rayon: bool,
    ) -> PoolState {
        let next = if already_in_rayon {
            PoolState::Disabled {
                reason: "engine thread joined a serial rayon pool before og_lanes_ready",
            }
        } else if threads <= 1 {
            PoolState::Disabled {
                reason: "worker pool started with <= 1 thread",
            }
        } else {
            PoolState::Ready { threads, pool }
        };
        self.set(next);
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_pool_state_transitions() {
        let cell = PoolStateCell::new(PoolState::Uninitialized);
        assert!(!cell.get().is_ready());
        assert_eq!(cell.get().threads(), 1);
        assert!(!cell.get().why().is_empty());

        // Premature serial rayon binding records an explicit diagnostic reason
        // instead of silently staying Uninitialized.
        let s = cell.resolve_ready(4, "web-workers", true);
        assert!(matches!(s, PoolState::Disabled { .. }));
        assert!(s.why().contains("og_lanes_ready"));

        // Single-thread pool transitions to Disabled.
        let s = cell.resolve_ready(1, "web-workers", false);
        assert!(matches!(s, PoolState::Disabled { .. }));

        // Multi-thread pool transitions cleanly to Ready.
        let s = cell.resolve_ready(4, "web-workers", false);
        assert!(s.is_ready());
        assert_eq!(s.threads(), 4);
        assert_eq!(s.pool_name(), "web-workers");
        assert_eq!(s.why(), "");
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    #[kani::unwind(16)]
    fn pool_state_pack_fast_roundtrips_for_all_thread_counts() {
        let threads: u32 = kani::any();
        let pool_kind: u8 = kani::any();
        kani::assume(pool_kind < 3);
        let pool = match pool_kind {
            0 => "native",
            1 => "web-workers",
            _ => "other",
        };
        let state = PoolState::Ready { threads, pool };
        if let Some(word) = pack_fast(state) {
            let unpacked = match word >> 24 {
                TAG_UNINIT => PoolState::Uninitialized,
                TAG_READY_NATIVE => PoolState::Ready {
                    threads: word & 0x00FF_FFFF,
                    pool: "native",
                },
                TAG_READY_WEB => PoolState::Ready {
                    threads: word & 0x00FF_FFFF,
                    pool: "web-workers",
                },
                _ => unreachable!("pack_fast never emits slow tag"),
            };
            assert_eq!(unpacked, state);
            assert!(threads <= 0x00FF_FFFF);
        } else {
            assert!(threads > 0x00FF_FFFF || pool == "other");
        }
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn pool_state_ready_and_diagnostic_invariants_hold() {
        let tag: u8 = kani::any();
        kani::assume(tag < 3);
        let threads: u32 = kani::any();
        let state = match tag {
            0 => PoolState::Uninitialized,
            1 => PoolState::Ready {
                threads,
                pool: "native",
            },
            _ => PoolState::Disabled { reason: "disabled" },
        };
        assert_eq!(state.is_ready(), state.threads() > 1);
        assert_eq!(state.is_ready(), state.why().is_empty());
        assert!(state.threads() >= 1);
    }
}
