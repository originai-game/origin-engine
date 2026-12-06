//! Declarative [`SpatialConstraint`] graph with deterministic topological
//! evaluation and cycle detection (`og-shape` v2).
//!
//! When a parameter changes (e.g. a table top's height or a chassis length),
//! re-running [`ConstraintGraph::solve`] deterministically recomputes every
//! dependent part's translation and yaw in topological order so parts never
//! drift or detach.

use crate::model::part_id::{AnchorRef, PartBounds3, PartId};
use glam::DVec3;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// A declarative spatial relationship binding one or more parts to anchors on
/// other parts.
#[derive(Clone, Debug, PartialEq)]
pub enum SpatialConstraint {
    /// Translates `target` so `target_anchor` coincides with `source_anchor + offset`.
    Snap {
        /// Part being moved.
        target: PartId,
        /// Anchor on `target` that will be aligned.
        target_anchor: AnchorRef,
        /// Reference anchor on another part.
        source_anchor: AnchorRef,
        /// Additional world-space offset in metres.
        offset: DVec3,
    },
    /// Attaches `child` onto `parent` so `child_anchor` coincides with
    /// `parent_anchor + offset`, inheriting the parent's placement.
    Attach {
        /// Child part being positioned.
        child: PartId,
        /// Parent part providing the reference frame.
        parent: PartId,
        /// Anchor on `parent`.
        parent_anchor: AnchorRef,
        /// Anchor on `child`.
        child_anchor: AnchorRef,
        /// Additional offset in metres.
        offset: DVec3,
    },
    /// Distributes `parts` evenly around a ring centred at `center_anchor`.
    Ring {
        /// Ordered parts placed around the ring.
        parts: Vec<PartId>,
        /// Anchor defining the ring centre.
        center_anchor: AnchorRef,
        /// Ring radius in metres.
        radius: f64,
        /// Starting angle in radians (`0` = `+X`).
        start_angle: f64,
    },
    /// Distributes `parts` on a regular 2D XZ grid starting at `origin_anchor`.
    Grid {
        /// Ordered parts placed row-major across the grid.
        parts: Vec<PartId>,
        /// Anchor defining grid cell `(0, 0)`.
        origin_anchor: AnchorRef,
        /// Number of columns along `+X`.
        cols: usize,
        /// Column spacing along `+X` in metres.
        spacing_x: f64,
        /// Row spacing along `+Z` in metres.
        spacing_z: f64,
    },
}

/// Error raised while validating or solving a [`ConstraintGraph`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConstraintError {
    /// A constraint referenced a part id not present in the part map.
    MissingPart(PartId),
    /// A [`AnchorRef::NamedAnchor`] was not defined on its part.
    MissingAnchor(PartId, String),
    /// A cyclic dependency was detected between parts.
    Cycle(Vec<PartId>),
}

impl fmt::Display for ConstraintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConstraintError::MissingPart(id) => {
                write!(f, "constraint references unknown part '{id}'")
            }
            ConstraintError::MissingAnchor(id, name) => {
                write!(f, "part '{id}' has no named anchor '{name}'")
            }
            ConstraintError::Cycle(ids) => {
                let joined: Vec<&str> = ids.iter().map(PartId::as_str).collect();
                write!(
                    f,
                    "cyclic spatial constraint involving: {}",
                    joined.join(", ")
                )
            }
        }
    }
}

impl std::error::Error for ConstraintError {}

/// Mutable placement state of one part solved by [`ConstraintGraph`].
#[derive(Clone, Debug, PartialEq)]
pub struct PartState {
    /// Semantic part identifier.
    pub id: PartId,
    /// Un-translated local bounding box in canonical metres (`+Y-up`, `+Z-front`).
    pub local_bounds: PartBounds3,
    /// Solved world translation in metres.
    pub translation: DVec3,
    /// Solved yaw rotation around `+Y` in radians.
    pub rotation_y: f64,
    /// Explicitly authored local anchors on this part (metres).
    pub anchors: BTreeMap<String, DVec3>,
}

impl PartState {
    /// Creates a part state at the origin with given local bounds.
    pub fn new(id: impl Into<PartId>, local_bounds: PartBounds3) -> Self {
        Self {
            id: id.into(),
            local_bounds,
            translation: DVec3::ZERO,
            rotation_y: 0.0,
            anchors: BTreeMap::new(),
        }
    }

    /// World-space bounding box (`local_bounds` shifted by `translation`).
    #[inline]
    pub fn world_bounds(&self) -> PartBounds3 {
        self.local_bounds.translated(self.translation)
    }

    /// Evaluates an [`AnchorRef`] in this part's local space.
    pub fn eval_local_anchor(&self, anchor: &AnchorRef) -> Result<DVec3, ConstraintError> {
        match anchor {
            AnchorRef::PartFace { face, u, v, .. } => {
                Ok(self.local_bounds.face_point(*face, *u, *v))
            }
            AnchorRef::PartEdge { edge, t, .. } => Ok(self.local_bounds.edge_point(*edge, *t)),
            AnchorRef::PartBounds { frac, .. } => Ok(self.local_bounds.bounds_point(*frac)),
            AnchorRef::NamedAnchor { part, name } => self
                .anchors
                .get(name)
                .copied()
                .ok_or_else(|| ConstraintError::MissingAnchor(part.clone(), name.clone())),
        }
    }

    /// Evaluates an [`AnchorRef`] in world space (`local + translation`).
    pub fn eval_world_anchor(&self, anchor: &AnchorRef) -> Result<DVec3, ConstraintError> {
        Ok(self.eval_local_anchor(anchor)? + self.translation)
    }
}

/// Ordered collection of [`SpatialConstraint`]s evaluated in deterministic
/// topological dependency order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConstraintGraph {
    /// Declared constraints.
    pub constraints: Vec<SpatialConstraint>,
}

impl ConstraintGraph {
    /// Creates an empty constraint graph.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a spatial constraint.
    pub fn push(&mut self, constraint: SpatialConstraint) {
        self.constraints.push(constraint);
    }

    /// Solves all constraints in deterministic topological order (Kahn's algorithm)
    /// and returns the solved part evaluation order.
    ///
    /// Fails with [`ConstraintError::Cycle`] on circular dependencies, or
    /// [`ConstraintError::MissingPart`] / [`ConstraintError::MissingAnchor`] on
    /// unresolved references.
    pub fn solve(
        &self,
        parts: &mut BTreeMap<PartId, PartState>,
    ) -> Result<Vec<PartId>, ConstraintError> {
        // Build deterministic dependency DAG: provider -> set of dependent parts.
        let mut all_nodes: BTreeSet<PartId> = parts.keys().cloned().collect();
        let mut deps: BTreeMap<PartId, BTreeSet<PartId>> = BTreeMap::new();
        let mut rev: BTreeMap<PartId, BTreeSet<PartId>> = BTreeMap::new();
        let mut part_constraints: BTreeMap<PartId, Vec<usize>> = BTreeMap::new();

        for (idx, c) in self.constraints.iter().enumerate() {
            match c {
                SpatialConstraint::Snap {
                    target,
                    target_anchor,
                    source_anchor,
                    ..
                } => {
                    require_part(parts, target)?;
                    require_part(parts, target_anchor.part())?;
                    require_part(parts, source_anchor.part())?;
                    let src = source_anchor.part().clone();
                    if &src == target {
                        return Err(ConstraintError::Cycle(vec![target.clone()]));
                    }
                    all_nodes.insert(target.clone());
                    all_nodes.insert(src.clone());
                    deps.entry(target.clone()).or_default().insert(src.clone());
                    rev.entry(src).or_default().insert(target.clone());
                    part_constraints
                        .entry(target.clone())
                        .or_default()
                        .push(idx);
                }
                SpatialConstraint::Attach {
                    child,
                    parent,
                    parent_anchor,
                    child_anchor,
                    ..
                } => {
                    require_part(parts, child)?;
                    require_part(parts, parent)?;
                    require_part(parts, parent_anchor.part())?;
                    require_part(parts, child_anchor.part())?;
                    if child == parent {
                        return Err(ConstraintError::Cycle(vec![child.clone()]));
                    }
                    deps.entry(child.clone())
                        .or_default()
                        .insert(parent.clone());
                    rev.entry(parent.clone()).or_default().insert(child.clone());
                    part_constraints.entry(child.clone()).or_default().push(idx);
                }
                SpatialConstraint::Ring {
                    parts: ring_parts,
                    center_anchor,
                    ..
                } => {
                    let src = center_anchor.part();
                    require_part(parts, src)?;
                    for p in ring_parts {
                        require_part(parts, p)?;
                        if p == src {
                            return Err(ConstraintError::Cycle(vec![p.clone()]));
                        }
                        deps.entry(p.clone()).or_default().insert(src.clone());
                        rev.entry(src.clone()).or_default().insert(p.clone());
                        part_constraints.entry(p.clone()).or_default().push(idx);
                    }
                }
                SpatialConstraint::Grid {
                    parts: grid_parts,
                    origin_anchor,
                    ..
                } => {
                    let src = origin_anchor.part();
                    require_part(parts, src)?;
                    for p in grid_parts {
                        require_part(parts, p)?;
                        if p == src {
                            return Err(ConstraintError::Cycle(vec![p.clone()]));
                        }
                        deps.entry(p.clone()).or_default().insert(src.clone());
                        rev.entry(src.clone()).or_default().insert(p.clone());
                        part_constraints.entry(p.clone()).or_default().push(idx);
                    }
                }
            }
        }

        // Kahn's topological sort with deterministic BTreeSet frontier.
        let mut in_degree: BTreeMap<PartId, usize> = BTreeMap::new();
        let mut ready: BTreeSet<PartId> = BTreeSet::new();
        for node in &all_nodes {
            let deg = deps.get(node).map_or(0, BTreeSet::len);
            in_degree.insert(node.clone(), deg);
            if deg == 0 {
                ready.insert(node.clone());
            }
        }

        let mut order = Vec::with_capacity(all_nodes.len());
        while let Some(next) = ready.pop_first() {
            order.push(next.clone());
            if let Some(children) = rev.get(&next) {
                for ch in children {
                    if let Some(d) = in_degree.get_mut(ch) {
                        *d = d.saturating_sub(1);
                        if *d == 0 {
                            ready.insert(ch.clone());
                        }
                    }
                }
            }
        }

        if order.len() < all_nodes.len() {
            let stuck: Vec<PartId> = in_degree
                .into_iter()
                .filter_map(|(id, deg)| (deg > 0).then_some(id))
                .collect();
            return Err(ConstraintError::Cycle(stuck));
        }

        // Evaluate each constraint in topological part order.
        let mut evaluated_constraints: BTreeSet<usize> = BTreeSet::new();
        for id in &order {
            let Some(indices) = part_constraints.get(id) else {
                continue;
            };
            for &idx in indices {
                if !evaluated_constraints.insert(idx) {
                    continue;
                }
                apply_constraint(&self.constraints[idx], parts)?;
            }
        }

        Ok(order)
    }
}

fn require_part(parts: &BTreeMap<PartId, PartState>, id: &PartId) -> Result<(), ConstraintError> {
    if parts.contains_key(id) {
        Ok(())
    } else {
        Err(ConstraintError::MissingPart(id.clone()))
    }
}

fn apply_constraint(
    c: &SpatialConstraint,
    parts: &mut BTreeMap<PartId, PartState>,
) -> Result<(), ConstraintError> {
    match c {
        SpatialConstraint::Snap {
            target,
            target_anchor,
            source_anchor,
            offset,
        } => {
            let src_pt = parts[source_anchor.part()].eval_world_anchor(source_anchor)?;
            let tgt_local = parts[target].eval_local_anchor(target_anchor)?;
            if let Some(st) = parts.get_mut(target) {
                st.translation = src_pt + *offset - tgt_local;
            }
        }
        SpatialConstraint::Attach {
            child,
            parent,
            parent_anchor,
            child_anchor,
            offset,
        } => {
            let parent_pt = parts[parent].eval_world_anchor(parent_anchor)?;
            let child_local = parts[child].eval_local_anchor(child_anchor)?;
            if let Some(st) = parts.get_mut(child) {
                st.translation = parent_pt + *offset - child_local;
            }
        }
        SpatialConstraint::Ring {
            parts: ring_parts,
            center_anchor,
            radius,
            start_angle,
        } => {
            let center = parts[center_anchor.part()].eval_world_anchor(center_anchor)?;
            let n = ring_parts.len();
            if n == 0 {
                return Ok(());
            }
            let step = core::f64::consts::TAU / n as f64;
            for (i, id) in ring_parts.iter().enumerate() {
                let angle = *start_angle + step * i as f64;
                let x = center.x + *radius * og_core::math::double::cos(angle);
                let z = center.z + *radius * og_core::math::double::sin(angle);
                if let Some(st) = parts.get_mut(id) {
                    let local_center = st.local_bounds.center();
                    st.translation = DVec3::new(
                        x - local_center.x,
                        center.y - st.local_bounds.min.y,
                        z - local_center.z,
                    );
                    st.rotation_y = -angle;
                }
            }
        }
        SpatialConstraint::Grid {
            parts: grid_parts,
            origin_anchor,
            cols,
            spacing_x,
            spacing_z,
        } => {
            let origin = parts[origin_anchor.part()].eval_world_anchor(origin_anchor)?;
            let cols = (*cols).max(1);
            for (i, id) in grid_parts.iter().enumerate() {
                let col = i % cols;
                let row = i / cols;
                let target = DVec3::new(
                    origin.x + col as f64 * *spacing_x,
                    origin.y,
                    origin.z + row as f64 * *spacing_z,
                );
                if let Some(st) = parts.get_mut(id) {
                    let local_center = st.local_bounds.center();
                    st.translation = DVec3::new(
                        target.x - local_center.x,
                        target.y - st.local_bounds.min.y,
                        target.z - local_center.z,
                    );
                }
            }
        }
    }
    Ok(())
}
