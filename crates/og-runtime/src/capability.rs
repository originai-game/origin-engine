//! Explicit, non-blocking modular WASM capability registry (`CapabilityVTable`).
//!
//! Replaces Binaryen `wasm-split` placeholder tables and synchronous XHR with
//! statically declared sidecar capability modules (`og-cap-*.wasm`) that load
//! asynchronously during the 4-track Parallel DAG Web Boot and register into
//! [`CapabilityRegistry`] before tick 0.
//!
//! Invariants:
//! - Every capability registration performs an explicit ABI version and
//!   `SIM_ABI_ID` / `HOST_BUILD_ID` handshake before installing its vtable.
//! - Calling an unloaded capability returns `Err(CapabilityError::NotLoaded)`
//!   immediately; the simulation tick never blocks on network or synchronous I/O.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

/// Wire ABI version shared between `og-runtime` / `og-host-web` and every
/// `og-cap-*.wasm` sidecar module.
pub const CAPABILITY_ABI_VERSION: u32 = 1;

/// Standard opcode: ABI handshake and build identity verification.
pub const OP_HANDSHAKE: u32 = 0;

/// Standard opcode: deterministic capability descriptor readout.
pub const OP_CAPABILITY_INFO: u32 = 1;

/// Standard opcode: deterministic domain self-check hash.
pub const OP_DOMAIN_HASH: u32 = 2;

/// Optional heavy capabilities that ship as independent async `.wasm` sidecars
/// outside the core `og-core.wasm` binary (RFC-01 §3.4.5, Seam 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum CapabilityId {
    /// 3D rigid-body physics (`rapier3d`, vehicles, 3D controllers, fracture).
    Physics3d = 0,
    /// Navigation meshes, grid A*, flow fields, and ORCA steering (`og-ai`).
    Nav = 1,
    /// Runtime procedural geometry and worldgen (`og-shape` + `og-worldgen`).
    Procgen = 2,
    /// Yarn Spinner 3.2 story VM and dialogue runtime (`og-story`).
    Story = 3,
    /// Neural motion inference (`og-anim` `motion` feature).
    Motion = 4,
    /// Software AV1 fallback decoder (`og-video-wasm` / `rav1d`).
    Av1 = 5,
}

impl CapabilityId {
    /// Total number of declared engine capabilities.
    pub const COUNT: usize = 6;

    /// All declared capabilities in canonical deterministic order.
    pub const ALL: [CapabilityId; Self::COUNT] = [
        Self::Physics3d,
        Self::Nav,
        Self::Procgen,
        Self::Story,
        Self::Motion,
        Self::Av1,
    ];

    /// Zero-based table slot index.
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Canonical lowercase identifier used in `manifest.json` and JS host APIs.
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Physics3d => "physics3d",
            Self::Nav => "nav",
            Self::Procgen => "procgen",
            Self::Story => "story",
            Self::Motion => "motion",
            Self::Av1 => "av1",
        }
    }

    /// Parses a canonical capability name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "physics3d" => Some(Self::Physics3d),
            "nav" => Some(Self::Nav),
            "procgen" => Some(Self::Procgen),
            "story" => Some(Self::Story),
            "motion" => Some(Self::Motion),
            "av1" => Some(Self::Av1),
            _ => None,
        }
    }

    /// Unhashed `.wasm` filename for this capability sidecar.
    #[inline]
    pub const fn wasm_file(self) -> &'static str {
        match self {
            Self::Physics3d => "og-cap-physics3d.wasm",
            Self::Nav => "og-cap-nav.wasm",
            Self::Procgen => "og-cap-procgen.wasm",
            Self::Story => "og-cap-story.wasm",
            Self::Motion => "og-cap-motion.wasm",
            Self::Av1 => "og-cap-av1.wasm",
        }
    }

    /// Cargo crate that produces this capability sidecar.
    #[inline]
    pub const fn crate_name(self) -> &'static str {
        match self {
            Self::Physics3d => "og-cap-physics3d",
            Self::Nav => "og-cap-nav",
            Self::Procgen => "og-cap-procgen",
            Self::Story => "og-cap-story",
            Self::Motion => "og-cap-motion",
            Self::Av1 => "og-video-wasm",
        }
    }
}

impl fmt::Display for CapabilityId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Errors produced during capability registration or dispatch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CapabilityError {
    /// Capability name does not match any known [`CapabilityId`].
    UnknownCapability(String),
    /// Capability was invoked before being registered (never triggers sync load).
    NotLoaded(CapabilityId),
    /// Capability is already registered in the active table.
    AlreadyRegistered(CapabilityId),
    /// Capability reported an incompatible [`CAPABILITY_ABI_VERSION`].
    AbiVersionMismatch {
        capability: CapabilityId,
        expected: u32,
        actual: u32,
    },
    /// Capability `SIM_ABI_ID` does not match the core runtime build.
    SimAbiMismatch {
        capability: CapabilityId,
        expected: String,
        actual: String,
    },
    /// Capability `HOST_BUILD_ID` does not match the core runtime build.
    HostBuildMismatch {
        capability: CapabilityId,
        expected: String,
        actual: String,
    },
    /// Capability `cap_call` returned a negative error status.
    DispatchFailed {
        capability: CapabilityId,
        op: u32,
        status: i32,
    },
}

impl fmt::Display for CapabilityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownCapability(name) => write!(f, "unknown capability '{name}'"),
            Self::NotLoaded(id) => write!(
                f,
                "capability '{id}' is not loaded; declare it in manifest.json so boot preloads it before tick 0"
            ),
            Self::AlreadyRegistered(id) => {
                write!(f, "capability '{id}' is already registered")
            }
            Self::AbiVersionMismatch {
                capability,
                expected,
                actual,
            } => write!(
                f,
                "capability '{capability}' ABI version mismatch: expected {expected}, got {actual}"
            ),
            Self::SimAbiMismatch {
                capability,
                expected,
                actual,
            } => write!(
                f,
                "capability '{capability}' SIM_ABI_ID mismatch: expected {expected}, got {actual}"
            ),
            Self::HostBuildMismatch {
                capability,
                expected,
                actual,
            } => write!(
                f,
                "capability '{capability}' HOST_BUILD_ID mismatch: expected {expected}, got {actual}"
            ),
            Self::DispatchFailed {
                capability,
                op,
                status,
            } => write!(
                f,
                "capability '{capability}' op {op} failed with status {status}"
            ),
        }
    }
}

impl std::error::Error for CapabilityError {}

/// Non-blocking linear-memory invocation interface backed by a loaded
/// `og-cap-*.wasm` `WebAssembly.Instance` (or in-process test/native backend).
pub trait CapabilityInvoker {
    /// Invokes opcode `op` with `payload` and returns the deterministic output bytes.
    fn call(&self, op: u32, payload: &[u8]) -> Result<Vec<u8>, i32>;
}

/// Closure adapter implementing [`CapabilityInvoker`].
struct FnInvoker<F>(F);

impl<F> CapabilityInvoker for FnInvoker<F>
where
    F: Fn(u32, &[u8]) -> Result<Vec<u8>, i32>,
{
    fn call(&self, op: u32, payload: &[u8]) -> Result<Vec<u8>, i32> {
        (self.0)(op, payload)
    }
}

/// Verified runtime handle for one loaded capability module.
#[derive(Clone)]
pub struct CapabilityVTable {
    pub capability: CapabilityId,
    pub abi_version: u32,
    pub sim_abi_id: String,
    pub host_build_id: String,
    pub invoker: Rc<dyn CapabilityInvoker>,
}

impl CapabilityVTable {
    /// Creates a vtable entry from an explicit [`CapabilityInvoker`].
    pub fn new(
        capability: CapabilityId,
        abi_version: u32,
        sim_abi_id: impl Into<String>,
        host_build_id: impl Into<String>,
        invoker: Rc<dyn CapabilityInvoker>,
    ) -> Self {
        Self {
            capability,
            abi_version,
            sim_abi_id: sim_abi_id.into(),
            host_build_id: host_build_id.into(),
            invoker,
        }
    }

    /// Creates a vtable entry from a closure.
    pub fn from_fn<F>(
        capability: CapabilityId,
        abi_version: u32,
        sim_abi_id: impl Into<String>,
        host_build_id: impl Into<String>,
        f: F,
    ) -> Self
    where
        F: Fn(u32, &[u8]) -> Result<Vec<u8>, i32> + 'static,
    {
        Self::new(
            capability,
            abi_version,
            sim_abi_id,
            host_build_id,
            Rc::new(FnInvoker(f)),
        )
    }

    /// Dispatches an opcode directly through this vtable.
    #[inline]
    pub fn invoke(&self, op: u32, payload: &[u8]) -> Result<Vec<u8>, CapabilityError> {
        self.invoker
            .call(op, payload)
            .map_err(|status| CapabilityError::DispatchFailed {
                capability: self.capability,
                op,
                status,
            })
    }
}

impl fmt::Debug for CapabilityVTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CapabilityVTable")
            .field("capability", &self.capability)
            .field("abi_version", &self.abi_version)
            .field("sim_abi_id", &self.sim_abi_id)
            .field("host_build_id", &self.host_build_id)
            .finish_non_exhaustive()
    }
}

/// Thread-local table of asynchronously loaded capability vtables.
pub struct CapabilityRegistry {
    slots: [Option<CapabilityVTable>; CapabilityId::COUNT],
    expected_sim_abi: String,
    expected_host_build: String,
    simulation_locked: bool,
}

impl Default for CapabilityRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl CapabilityRegistry {
    /// Creates an empty registry bound to the compiled `og-core` build identities.
    pub fn new() -> Self {
        Self::with_identities(
            og_core::build_identity::sim_abi(),
            og_core::build_identity::host_build(),
        )
    }

    /// Creates an empty registry expecting explicit `SIM_ABI_ID` and `HOST_BUILD_ID`.
    pub fn with_identities(sim_abi: impl Into<String>, host_build: impl Into<String>) -> Self {
        Self {
            slots: [const { None }; CapabilityId::COUNT],
            expected_sim_abi: sim_abi.into(),
            expected_host_build: host_build.into(),
            simulation_locked: false,
        }
    }

    /// Expected `SIM_ABI_ID` for handshake validation.
    #[inline]
    pub fn expected_sim_abi(&self) -> &str {
        &self.expected_sim_abi
    }

    /// Expected `HOST_BUILD_ID` for handshake validation.
    #[inline]
    pub fn expected_host_build(&self) -> &str {
        &self.expected_host_build
    }

    /// Marks that tick 0 is about to begin (all boot capabilities have settled).
    pub fn lock_for_simulation(&mut self) {
        self.simulation_locked = true;
    }

    /// Whether simulation has started.
    #[inline]
    pub fn is_simulation_locked(&self) -> bool {
        self.simulation_locked
    }

    /// Validates ABI version and build identities, then installs `vtable`.
    pub fn register(&mut self, vtable: CapabilityVTable) -> Result<(), CapabilityError> {
        let id = vtable.capability;
        if vtable.abi_version != CAPABILITY_ABI_VERSION {
            return Err(CapabilityError::AbiVersionMismatch {
                capability: id,
                expected: CAPABILITY_ABI_VERSION,
                actual: vtable.abi_version,
            });
        }
        if vtable.sim_abi_id.is_empty() || vtable.sim_abi_id != self.expected_sim_abi {
            return Err(CapabilityError::SimAbiMismatch {
                capability: id,
                expected: self.expected_sim_abi.clone(),
                actual: vtable.sim_abi_id,
            });
        }
        if vtable.host_build_id.is_empty() || vtable.host_build_id != self.expected_host_build {
            return Err(CapabilityError::HostBuildMismatch {
                capability: id,
                expected: self.expected_host_build.clone(),
                actual: vtable.host_build_id,
            });
        }
        let slot = &mut self.slots[id.index()];
        if slot.is_some() {
            return Err(CapabilityError::AlreadyRegistered(id));
        }
        *slot = Some(vtable);
        Ok(())
    }

    /// Removes a previously registered capability vtable.
    pub fn unregister(&mut self, id: CapabilityId) -> bool {
        self.slots[id.index()].take().is_some()
    }

    /// Returns true if `id` is currently registered.
    #[inline]
    pub fn is_loaded(&self, id: CapabilityId) -> bool {
        self.slots[id.index()].is_some()
    }

    /// Returns a reference to the registered vtable for `id`.
    #[inline]
    pub fn get(&self, id: CapabilityId) -> Option<&CapabilityVTable> {
        self.slots[id.index()].as_ref()
    }

    /// All currently registered capabilities in canonical deterministic order.
    pub fn loaded(&self) -> Vec<CapabilityId> {
        CapabilityId::ALL
            .into_iter()
            .filter(|&id| self.is_loaded(id))
            .collect()
    }

    /// Canonical names of all currently registered capabilities.
    pub fn loaded_names(&self) -> Vec<&'static str> {
        self.loaded()
            .into_iter()
            .map(CapabilityId::as_str)
            .collect()
    }

    /// Invokes a registered capability synchronously without ever triggering a
    /// blocking load. Returns [`CapabilityError::NotLoaded`] if absent.
    pub fn invoke(
        &self,
        id: CapabilityId,
        op: u32,
        payload: &[u8],
    ) -> Result<Vec<u8>, CapabilityError> {
        let vtable = self.slots[id.index()]
            .as_ref()
            .ok_or(CapabilityError::NotLoaded(id))?;
        vtable.invoke(op, payload)
    }

    /// Clears all registered capabilities and unlocks simulation state.
    pub fn clear(&mut self) {
        for slot in &mut self.slots {
            *slot = None;
        }
        self.simulation_locked = false;
    }
}

thread_local! {
    static REGISTRY: RefCell<CapabilityRegistry> = RefCell::new(CapabilityRegistry::new());
}

/// Registers a verified [`CapabilityVTable`] on the current runtime thread.
pub fn register_capability(vtable: CapabilityVTable) -> Result<(), CapabilityError> {
    REGISTRY.with(|r| r.borrow_mut().register(vtable))
}

/// Unregisters a capability on the current runtime thread.
pub fn unregister_capability(id: CapabilityId) -> bool {
    REGISTRY.with(|r| r.borrow_mut().unregister(id))
}

/// Whether `id` is registered on the current runtime thread.
pub fn is_capability_loaded(id: CapabilityId) -> bool {
    REGISTRY.with(|r| r.borrow().is_loaded(id))
}

/// All registered capabilities on the current runtime thread.
pub fn loaded_capabilities() -> Vec<CapabilityId> {
    REGISTRY.with(|r| r.borrow().loaded())
}

/// Canonical names of all registered capabilities on the current runtime thread.
pub fn loaded_capability_names() -> Vec<&'static str> {
    REGISTRY.with(|r| r.borrow().loaded_names())
}

/// Invokes a registered capability on the current runtime thread.
pub fn invoke_capability(
    id: CapabilityId,
    op: u32,
    payload: &[u8],
) -> Result<Vec<u8>, CapabilityError> {
    let vtable = REGISTRY.with(|r| r.borrow().get(id).cloned());
    let vtable = vtable.ok_or(CapabilityError::NotLoaded(id))?;
    vtable.invoke(op, payload)
}

/// Locks the thread-local capability registry as simulation begins.
pub fn lock_capabilities_for_simulation() {
    REGISTRY.with(|r| r.borrow_mut().lock_for_simulation());
}

/// Whether the thread-local capability registry is locked for simulation.
pub fn is_capabilities_simulation_locked() -> bool {
    REGISTRY.with(|r| r.borrow().is_simulation_locked())
}

/// Resets the thread-local capability registry to current build identities.
pub fn reset_capabilities() {
    REGISTRY.with(|r| *r.borrow_mut() = CapabilityRegistry::new());
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_SIM: &str = "1111111111111111111111111111111111111111111111111111111111111111";
    const TEST_HOST: &str = "2222222222222222222222222222222222222222222222222222222222222222";

    #[test]
    fn capability_id_roundtrips_and_metadata() {
        assert_eq!(CapabilityId::ALL.len(), CapabilityId::COUNT);
        for (idx, id) in CapabilityId::ALL.into_iter().enumerate() {
            assert_eq!(id.index(), idx);
            assert_eq!(CapabilityId::from_name(id.as_str()), Some(id));
            assert!(id.wasm_file().starts_with("og-cap-"));
            assert!(id.wasm_file().ends_with(".wasm"));
            assert!(!id.crate_name().is_empty());
        }
        assert_eq!(CapabilityId::from_name("unknown"), None);
        assert_eq!(CapabilityId::Av1.crate_name(), "og-video-wasm");
    }

    #[test]
    fn registry_enforces_abi_and_build_identity_handshake() {
        let mut reg = CapabilityRegistry::with_identities(TEST_SIM, TEST_HOST);

        let bad_abi = CapabilityVTable::from_fn(
            CapabilityId::Physics3d,
            CAPABILITY_ABI_VERSION + 1,
            TEST_SIM,
            TEST_HOST,
            |_, _| Ok(Vec::new()),
        );
        assert_eq!(
            reg.register(bad_abi),
            Err(CapabilityError::AbiVersionMismatch {
                capability: CapabilityId::Physics3d,
                expected: CAPABILITY_ABI_VERSION,
                actual: CAPABILITY_ABI_VERSION + 1,
            })
        );

        let bad_sim = CapabilityVTable::from_fn(
            CapabilityId::Nav,
            CAPABILITY_ABI_VERSION,
            "deadbeef",
            TEST_HOST,
            |_, _| Ok(Vec::new()),
        );
        assert_eq!(
            reg.register(bad_sim),
            Err(CapabilityError::SimAbiMismatch {
                capability: CapabilityId::Nav,
                expected: TEST_SIM.into(),
                actual: "deadbeef".into(),
            })
        );

        let bad_host = CapabilityVTable::from_fn(
            CapabilityId::Story,
            CAPABILITY_ABI_VERSION,
            TEST_SIM,
            "cafebabe",
            |_, _| Ok(Vec::new()),
        );
        assert_eq!(
            reg.register(bad_host),
            Err(CapabilityError::HostBuildMismatch {
                capability: CapabilityId::Story,
                expected: TEST_HOST.into(),
                actual: "cafebabe".into(),
            })
        );
        assert!(reg.loaded().is_empty());
    }

    #[test]
    fn registry_registers_dispatches_and_rejects_unloaded_without_blocking() {
        let mut reg = CapabilityRegistry::with_identities(TEST_SIM, TEST_HOST);
        reg.lock_for_simulation();
        assert!(reg.is_simulation_locked());
        assert_eq!(
            reg.invoke(CapabilityId::Physics3d, OP_HANDSHAKE, &[]),
            Err(CapabilityError::NotLoaded(CapabilityId::Physics3d))
        );

        let mut reg = CapabilityRegistry::with_identities(TEST_SIM, TEST_HOST);
        let vtable = CapabilityVTable::from_fn(
            CapabilityId::Procgen,
            CAPABILITY_ABI_VERSION,
            TEST_SIM,
            TEST_HOST,
            |op, payload| {
                if op == OP_DOMAIN_HASH {
                    let mut out = Vec::with_capacity(payload.len() + 4);
                    out.extend_from_slice(&op.to_le_bytes());
                    out.extend_from_slice(payload);
                    Ok(out)
                } else {
                    Err(-1)
                }
            },
        );
        reg.register(vtable.clone()).expect("valid registration");
        assert_eq!(
            reg.register(vtable),
            Err(CapabilityError::AlreadyRegistered(CapabilityId::Procgen))
        );
        assert!(reg.is_loaded(CapabilityId::Procgen));
        assert_eq!(reg.loaded_names(), vec!["procgen"]);

        let reply = reg
            .invoke(CapabilityId::Procgen, OP_DOMAIN_HASH, b"seed=42")
            .expect("dispatch ok");
        assert_eq!(&reply[..4], &OP_DOMAIN_HASH.to_le_bytes());
        assert_eq!(&reply[4..], b"seed=42");
        assert_eq!(
            reg.invoke(CapabilityId::Procgen, 99, &[]),
            Err(CapabilityError::DispatchFailed {
                capability: CapabilityId::Procgen,
                op: 99,
                status: -1,
            })
        );

        assert!(reg.unregister(CapabilityId::Procgen));
        assert!(!reg.is_loaded(CapabilityId::Procgen));
        assert_eq!(
            reg.invoke(CapabilityId::Procgen, OP_DOMAIN_HASH, &[]),
            Err(CapabilityError::NotLoaded(CapabilityId::Procgen))
        );
    }

    #[test]
    fn thread_local_registry_roundtrip() {
        reset_capabilities();
        let sim = og_core::build_identity::sim_abi();
        let host = og_core::build_identity::host_build();
        let vtable = CapabilityVTable::from_fn(
            CapabilityId::Motion,
            CAPABILITY_ABI_VERSION,
            sim,
            host,
            |_, payload| Ok(payload.iter().rev().copied().collect()),
        );
        register_capability(vtable).expect("register motion");
        assert!(is_capability_loaded(CapabilityId::Motion));
        assert_eq!(loaded_capabilities(), vec![CapabilityId::Motion]);
        assert_eq!(
            invoke_capability(CapabilityId::Motion, 16, b"abc").expect("invoke"),
            b"cba"
        );
        lock_capabilities_for_simulation();
        assert!(is_capabilities_simulation_locked());
        reset_capabilities();
        assert!(loaded_capabilities().is_empty());
    }
}
