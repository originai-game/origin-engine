#![og::part(ui)]

/// A store's stable checkpoint identity. Stores are created in a named scope.
pub trait UiSource {
    /// The owning scope.
    #[og::prop]
    #[og::host(false)]
    const scope: String;
    /// The store ID within that scope.
    #[og::prop]
    #[og::host(false)]
    const id: String;
}

/// A keyed collection's identity rule. The key is data, never the row index.
pub struct UiCollectionDesc {
    /// The row field containing a nonempty string key; empty means id.
    #[og::optional]
    pub key: String,
}

/// Named presentation stores for one world, following the svelte/store contract: the TSX UI reads them. Re-register the same IDs on reload to preserve source values. Store generics describe the game's TypeScript values without a static wire-domain constraint; source writes and checkpoints validate serialization at runtime.
pub trait UiScope {
    /// The stable scope ID.
    #[og::prop]
    #[og::host(false)]
    const id: String;
    /// Create a named writable store with subscribe, set and update. Re-registration preserves its checkpointed value. Failures are reported by takeErrors; setters also return Result.
    #[og::host(false)]
    fn writable<T: WireValue>(
        /// An explicit, nonempty stable store ID.
        id: String,
        /// The initial serializable value, used only for a new store.
        initial: T,
    ) -> UiWritable<T>;
    /// Create a named readable store. start runs when its first subscriber arrives and its cleanup runs when the last leaves. No promises, timers or wall-clock work in a tick.
    #[og::host(false)]
    fn readable<T: WireValue>(
        /// The stable store ID.
        id: String,
        /// The initial serializable value.
        initial: T,
        /// The synchronous start/stop notifier.
        #[og::optional]
        start: UiStart<T>,
    ) -> UiReadable<T>;
    /// Derive a store synchronously from one store or a tuple of stores. Inputs are explicit and settle before subscribers run; undeclared reads and reentrant writes report errors in every build. Failure preserves the last good value, or the optional initial fallback; without either it reports an error and yields undefined.
    #[og::host(false)]
    fn derived<S: UiStores, T: WireValue>(
        /// The stable derived store ID, also its callback reload identity.
        id: String,
        /// One named store or a readonly tuple of named stores from this world.
        stores: S,
        /// A pure synchronous function of the input values.
        compute: UiDerive<S, T>,
        /// An optional fallback if the first computation fails.
        #[og::optional]
        initial: T,
    ) -> UiReadable<T>;
    /// Read a store by subscribing and immediately unsubscribing, as svelte/store get does.
    #[og::host(false)]
    fn get<T: WireValue>(
        /// The named store.
        store: UiReadable<T>,
    ) -> T;
    /// The engine-specific store: ordered rows with stable string keys, plus insert, remove, move and field patch. Duplicate keys and key-changing patches are refused. Re-registration keeps data and order.
    #[og::host(false)]
    fn collection<T: WireValue>(
        /// The stable collection ID.
        id: String,
        /// Initial rows, used only for a new collection.
        items: List<T>,
        /// The key field.
        #[og::optional]
        desc: UiCollectionDesc,
    ) -> UiCollection<T>;
    /// Drain operation and scheduler errors naming scope and store. Errors are reported in publish too; the scheduler never throws into the engine.
    #[og::host(false)]
    fn takeErrors() -> List<String>;
    /// Remove the scope's stores and subscriptions and run start/stop cleanups.
    #[og::host(false)]
    fn dispose() -> Result<Void>;
}

/// Options for [`scope`].
#[og::desc]
pub struct UiScopeDesc {
    /// Keep this scope outside world snapshots and restores (the session's own
    /// stores, such as a saved fresh-start snapshot or in-memory checkpoint).
    /// False by default: ordinary UI scopes are saved with `world.snapshot`
    /// and put back by `world.restore`.
    pub session: bool,
}

/// Named svelte/store-compatible presentation data, owned by TypeScript on the same signals graph as TSX. Only source-value OGWire checkpoints enter Rust; derived callbacks and subscriptions stay in TypeScript. By default a snapshot holds the source values and world.restore puts them back before a system reads them; with `desc.session` true the scope lives on the world across restores and is left out of snapshots.
#[og::host(false)]
pub fn scope(
    /// The world that owns the presentation checkpoint.
    world: World,
    /// An explicit, nonempty stable scope name.
    id: String,
    /// Whether the scope is session-scoped (excluded from snapshots and preserved across world.restore).
    #[og::optional]
    desc: UiScopeDesc,
) -> UiScope {
}
