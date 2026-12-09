//! Pre-compiled [`QueryPlan`]: resolves component names once and caches
//! matching archetype indices across steady-state ticks (zero per-query
//! `Vec<String>` parsing or archetype rescans).

use crate::query::{QueryAccess, QueryDesc, QueryIter};
use crate::world::World;
use og_core::Result;
use std::sync::Arc;

/// A compiled query bound to a world's type registry.
#[derive(Clone, Debug)]
pub struct QueryPlan {
    pub(crate) access: Arc<QueryAccess>,
    /// Cached indices into `World::archetypes` that match `access`.
    pub(crate) matched: Vec<usize>,
    /// Number of archetypes present in `World` when `matched` was last updated.
    pub(crate) scanned_archetypes: usize,
    /// `World::restores` counter when `matched` was last updated.
    pub(crate) restore_epoch: u64,
}

impl QueryPlan {
    /// Compiles `desc` once against `world`'s registry.
    pub fn compile(world: &World, desc: &QueryDesc) -> Result<Self> {
        let access = Arc::new(QueryAccess::resolve(&world.registry, desc, "query plan")?);
        Ok(Self::from_access(world, access))
    }

    pub(crate) fn from_access(world: &World, access: Arc<QueryAccess>) -> Self {
        let mut plan = Self {
            access,
            matched: Vec::new(),
            scanned_archetypes: 0,
            restore_epoch: world.restores,
        };
        plan.sync(world);
        plan
    }

    /// Incrementally scans only newly created archetypes (or rebuilds after restore).
    pub(crate) fn sync(&mut self, world: &World) {
        if self.restore_epoch != world.restores || self.scanned_archetypes > world.archetypes.len()
        {
            self.matched.clear();
            self.scanned_archetypes = 0;
            self.restore_epoch = world.restores;
        }
        let total = world.archetypes.len();
        for (idx, arch) in world
            .archetypes
            .iter()
            .enumerate()
            .skip(self.scanned_archetypes)
        {
            if self.access.matches(arch) {
                self.matched.push(idx);
            }
        }
        self.scanned_archetypes = total;
    }

    /// Number of archetypes currently cached as matching this plan.
    pub fn matched_archetype_count(&self) -> usize {
        self.matched.len()
    }

    /// Executes this compiled plan against `world` without re-resolving names.
    pub fn iter<'w>(&'w mut self, world: &'w World) -> QueryIter<'w> {
        self.sync(world);
        QueryIter::from_plan(
            world,
            self.access.clone(),
            &self.matched,
            world.world_since(),
        )
    }
}
