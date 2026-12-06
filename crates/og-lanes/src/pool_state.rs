//! Explicit thread-pool lifecycle state machine for `og-lanes` v2.
//!
//! Replaces implicit `READY == 0` booleans so premature serial work or failed
//! worker initialization transitions explicitly to [`PoolState::Disabled`] with
//! a diagnostic reason surfaced to `og-probe` (`dump_lanes`).

use std::sync::Mutex;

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

/// Synchronized cell holding a [`PoolState`] with explicit transition validation.
pub struct PoolStateCell {
    inner: Mutex<PoolState>,
}

impl PoolStateCell {
    pub const fn new(initial: PoolState) -> Self {
        Self {
            inner: Mutex::new(initial),
        }
    }

    pub fn get(&self) -> PoolState {
        *self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set(&self, next: PoolState) {
        *self.inner.lock().unwrap_or_else(|e| e.into_inner()) = next;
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
