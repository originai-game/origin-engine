//! Pure-Rust priority queue with `Frame` > `Background` > `Held` ordering and
//! bounded in-flight concurrency, used by the `wasm32` pipeline scheduler and
//! tested natively.

use super::Priority;
use std::collections::VecDeque;

pub(crate) struct PriorityQueue<T> {
    frame: VecDeque<(u64, T)>,
    background: VecDeque<(u64, T)>,
    held: Vec<(u64, T)>,
    background_released: bool,
    in_flight_frame: usize,
    in_flight_background: usize,
    max_in_flight: usize,
    next_id: u64,
}

impl<T> PriorityQueue<T> {
    pub(crate) fn new(max_in_flight: usize) -> Self {
        Self {
            frame: VecDeque::new(),
            background: VecDeque::new(),
            held: Vec::new(),
            background_released: false,
            in_flight_frame: 0,
            in_flight_background: 0,
            max_in_flight: max_in_flight.max(1),
            next_id: 1,
        }
    }

    pub(crate) fn set_max_in_flight(&mut self, max_in_flight: usize) {
        self.max_in_flight = max_in_flight.max(1);
    }

    pub(crate) fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        id
    }

    /// Enqueues `(id, item)` at `priority`. Returns `true` when the item is
    /// immediately active (`frame` or released `background`), or `false` when
    /// parked in `held` until [`Self::release_background`].
    pub(crate) fn push(&mut self, id: u64, priority: Priority, item: T) -> bool {
        match priority {
            Priority::Frame => {
                self.frame.push_back((id, item));
                true
            }
            Priority::Background => {
                if self.background_released {
                    self.background.push_back((id, item));
                    true
                } else {
                    self.held.push((id, item));
                    false
                }
            }
        }
    }

    /// Moves all held background items into the active background queue and
    /// returns how many items became active.
    pub(crate) fn release_background(&mut self) -> usize {
        self.background_released = true;
        let moved = self.held.len();
        if moved > 0 {
            self.background.extend(self.held.drain(..));
        }
        moved
    }

    /// Promotes a queued item to the front of the `Frame` queue.
    /// Returns `Some(true)` if it moved out of `held` (becoming newly active),
    /// `Some(false)` if it moved from `background` or `frame`, or `None` if
    /// not found in any queue.
    pub(crate) fn promote(&mut self, id: u64) -> Option<bool> {
        if let Some(i) = self.held.iter().position(|(j, _)| *j == id) {
            let item = self.held.remove(i).1;
            self.frame.push_front((id, item));
            return Some(true);
        }
        if let Some(i) = self.background.iter().position(|(j, _)| *j == id) {
            let item = self.background.remove(i)?.1;
            self.frame.push_front((id, item));
            return Some(false);
        }
        if let Some(i) = self.frame.iter().position(|(j, _)| *j == id) {
            let item = self.frame.remove(i)?.1;
            self.frame.push_front((id, item));
            return Some(false);
        }
        None
    }

    /// Cancels a queued item before dispatch. Returns `Some((was_active, item))`
    /// where `was_active` is `false` for `held` items and `true` for `frame` /
    /// `background` items.
    pub(crate) fn cancel(&mut self, id: u64) -> Option<(bool, T)> {
        if let Some(i) = self.held.iter().position(|(j, _)| *j == id) {
            return Some((false, self.held.remove(i).1));
        }
        if let Some(i) = self.background.iter().position(|(j, _)| *j == id) {
            return Some((true, self.background.remove(i)?.1));
        }
        if let Some(i) = self.frame.iter().position(|(j, _)| *j == id) {
            return Some((true, self.frame.remove(i)?.1));
        }
        None
    }

    /// Resets per-device release state when a WebGPU device is recovered so
    /// speculative background compiles wait again until the first frames land.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn reset_device(&mut self) {
        self.background_released = false;
        self.held.extend(self.background.drain(..));
    }

    /// Pops the next dispatchable item if in-flight concurrency is below
    /// `max_in_flight`, always draining `Frame` before `Background`.
    /// When `max_in_flight >= 2`, at least one slot is reserved for `Frame`
    /// compiles so `Background` work cannot saturate all slots.
    pub(crate) fn pop_next(&mut self) -> Option<(u64, Priority, T)> {
        if self.in_flight_frame + self.in_flight_background >= self.max_in_flight {
            return None;
        }
        if let Some((id, item)) = self.frame.pop_front() {
            self.in_flight_frame += 1;
            return Some((id, Priority::Frame, item));
        }
        if (self.max_in_flight <= 1 || self.in_flight_background + 1 < self.max_in_flight)
            && let Some((id, item)) = self.background.pop_front()
        {
            self.in_flight_background += 1;
            return Some((id, Priority::Background, item));
        }
        None
    }

    /// Marks one dispatched item of `priority` finished.
    pub(crate) fn finish(&mut self, priority: Priority) {
        match priority {
            Priority::Frame => self.in_flight_frame = self.in_flight_frame.saturating_sub(1),
            Priority::Background => {
                self.in_flight_background = self.in_flight_background.saturating_sub(1)
            }
        }
    }

    /// Count of queued and in-flight `Frame`-priority items (excludes `Background` and `Held`).
    pub(crate) fn frame_pending(&self) -> usize {
        self.frame.len() + self.in_flight_frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_preempts_background_and_held_respects_release() {
        let mut q = PriorityQueue::new(2);
        let h1 = q.alloc_id();
        assert!(!q.push(h1, Priority::Background, "held-1"));
        assert_eq!(q.frame_pending(), 0);
        assert!(q.pop_next().is_none());

        let f1 = q.alloc_id();
        assert!(q.push(f1, Priority::Frame, "frame-1"));
        assert_eq!(q.frame_pending(), 1);

        assert_eq!(q.release_background(), 1);
        let b2 = q.alloc_id();
        assert!(q.push(b2, Priority::Background, "bg-2"));
        let f2 = q.alloc_id();
        assert!(q.push(f2, Priority::Frame, "frame-2"));
        assert_eq!(q.frame_pending(), 2);

        // Concurrency cap 2: pops both Frame items before Background.
        assert_eq!(q.pop_next(), Some((f1, Priority::Frame, "frame-1")));
        assert_eq!(q.pop_next(), Some((f2, Priority::Frame, "frame-2")));
        assert!(q.pop_next().is_none());
        // Raising concurrency cap lets the next queued item dispatch immediately.
        q.set_max_in_flight(3);
        assert_eq!(q.pop_next(), Some((h1, Priority::Background, "held-1")));
        q.set_max_in_flight(2);
        assert!(q.pop_next().is_none());
        assert_eq!(q.frame_pending(), 2);

        q.finish(Priority::Frame);
        assert_eq!(q.frame_pending(), 1);
        q.finish(Priority::Frame);
        assert_eq!(q.frame_pending(), 0);
        // With h1 (Background) still in flight at max_in_flight == 2, the
        // remaining slot stays reserved for Frame until h1 completes.
        assert!(q.pop_next().is_none());
        q.finish(Priority::Background);
        assert_eq!(q.pop_next(), Some((b2, Priority::Background, "bg-2")));
        q.finish(Priority::Background);
        assert!(q.pop_next().is_none());
    }

    #[test]
    fn promote_and_cancel_distinguish_held_vs_active() {
        let mut q = PriorityQueue::new(1);
        let h1 = q.alloc_id();
        let h2 = q.alloc_id();
        let f1 = q.alloc_id();
        assert!(!q.push(h1, Priority::Background, "h1"));
        assert!(!q.push(h2, Priority::Background, "h2"));
        assert!(q.push(f1, Priority::Frame, "f1"));

        // Cancelling a held item reports was_active = false.
        assert_eq!(q.cancel(h2), Some((false, "h2")));
        // Promoting a held item moves it to the front of frame and reports was_held = true.
        assert_eq!(q.promote(h1), Some(true));
        assert_eq!(q.frame_pending(), 2);
        assert_eq!(q.pop_next(), Some((h1, Priority::Frame, "h1")));

        // Cancelling an active frame item reports was_active = true.
        assert_eq!(q.cancel(f1), Some((true, "f1")));
        assert_eq!(q.frame_pending(), 1);
        q.finish(Priority::Frame);
        assert_eq!(q.frame_pending(), 0);
    }

    #[test]
    fn background_reserves_one_frame_slot_without_starving_single_slot() {
        // max_in_flight = 2: Background uses at most 1 slot, keeping 1 for Frame.
        let mut q = PriorityQueue::new(2);
        q.release_background();
        let b1 = q.alloc_id();
        let b2 = q.alloc_id();
        q.push(b1, Priority::Background, "b1");
        q.push(b2, Priority::Background, "b2");
        assert_eq!(q.pop_next(), Some((b1, Priority::Background, "b1")));
        assert!(q.pop_next().is_none());

        // A Frame compile immediately takes the reserved second slot.
        let f1 = q.alloc_id();
        q.push(f1, Priority::Frame, "f1");
        assert_eq!(q.pop_next(), Some((f1, Priority::Frame, "f1")));
        assert!(q.pop_next().is_none());

        q.finish(Priority::Background);
        q.finish(Priority::Frame);
        assert_eq!(q.pop_next(), Some((b2, Priority::Background, "b2")));
        q.finish(Priority::Background);

        // max_in_flight = 1: single-slot devices must not starve Background.
        let mut q1 = PriorityQueue::new(1);
        q1.release_background();
        let solo = q1.alloc_id();
        q1.push(solo, Priority::Background, "solo");
        assert_eq!(q1.pop_next(), Some((solo, Priority::Background, "solo")));
        assert!(q1.pop_next().is_none());
        q1.finish(Priority::Background);
    }
}
