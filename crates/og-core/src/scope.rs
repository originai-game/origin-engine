//! Simulation vs Session state scoping (Seam 1).
//!
//! Every ECS component, resource, event, and state block belongs to a single
//! [`StateScope`]. Only [`StateScope::Sim`] participates in deterministic world
//! hashing (`World::world_hash`, `og_net::shared_hash`) and `SnapshotMode::SimOnly`
//! rollback/lockstep snapshots.

/// Determines whether a piece of ECS state is authoritative simulation state or
/// local-peer session state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum StateScope {
    /// Authoritative simulation state: hashed by `World::world_hash()` and
    /// `og_net::shared_hash()`, and included in `SnapshotMode::SimOnly`.
    Sim = 0,
    /// Per-peer / local session state (input devices, local audio volume sliders,
    /// local camera settings, locally delivered host events): never hashed. A
    /// `SnapshotMode::SimOnly` holds it only where an entity carries it.
    Session = 1,
}

impl StateScope {
    /// Returns `true` for [`StateScope::Sim`].
    #[inline]
    pub const fn is_sim(self) -> bool {
        matches!(self, Self::Sim)
    }

    /// Returns `true` for [`StateScope::Session`].
    #[inline]
    pub const fn is_session(self) -> bool {
        matches!(self, Self::Session)
    }
}

/// Which scopes a snapshot or stream covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SnapshotMode {
    /// Only [`StateScope::Sim`], and the entities with all they carry
    /// (lockstep sync, rollback, deterministic replay).
    SimOnly,
    /// Both [`StateScope::Sim`] and [`StateScope::Session`] (full local save/reload).
    Full,
}

impl SnapshotMode {
    /// Whether `scope` is included in this snapshot mode.
    #[inline]
    pub const fn includes(self, scope: StateScope) -> bool {
        match self {
            Self::SimOnly => scope.is_sim(),
            Self::Full => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_repr_and_snapshot_filtering() {
        assert_eq!(StateScope::Sim as u8, 0);
        assert_eq!(StateScope::Session as u8, 1);
        assert!(StateScope::Sim.is_sim());
        assert!(!StateScope::Sim.is_session());
        assert!(StateScope::Session.is_session());
        assert!(!StateScope::Session.is_sim());

        assert!(SnapshotMode::SimOnly.includes(StateScope::Sim));
        assert!(!SnapshotMode::SimOnly.includes(StateScope::Session));
        assert!(SnapshotMode::Full.includes(StateScope::Sim));
        assert!(SnapshotMode::Full.includes(StateScope::Session));
    }
}
