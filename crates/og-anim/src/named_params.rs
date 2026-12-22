//! Named `AnimationGraph` parameters (32 slots + trigger bitmask) and unified
//! skeleton bone-name addressing (`BoneRef`).
//!
//! Replaces positional `p0..p7` addressing and the split between `skinJoints`
//! and `Animation.nodes` indices with name-based resolution and unit-scale
//! bone attachment helpers.

use crate::asset::SkeletonAsset;
use crate::graph::GraphAsset;
use crate::schema::{AnimationGraph, BoneAttachment, MAX_GRAPH_PARAMS};
use og_core::glam::{Mat4, Vec3};
use og_core::{Error, ErrorKind, Result, Str64};
use std::collections::BTreeMap;

/// A typed value written to a named `AnimationGraph` parameter slot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamValue {
    /// Continuous numeric parameter.
    Float(f32),
    /// Boolean parameter stored as `0.0` (false) or `1.0` (true).
    Bool(bool),
    /// One-shot trigger parameter: sets its bit in `AnimationGraph::triggers`
    /// and is consumed automatically after transition evaluation.
    Trigger,
}

impl From<f32> for ParamValue {
    fn from(v: f32) -> Self {
        ParamValue::Float(v)
    }
}

impl From<bool> for ParamValue {
    fn from(v: bool) -> Self {
        ParamValue::Bool(v)
    }
}

/// Fast name-to-slot lookup table derived from a [`GraphAsset`]'s `params` list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParamTable {
    slots: BTreeMap<String, u8>,
}

impl ParamTable {
    /// Builds a slot lookup table from a graph's declared parameter names.
    pub fn from_graph(graph: &GraphAsset) -> Self {
        let mut slots = BTreeMap::new();
        for (i, name) in graph.params.iter().enumerate().take(MAX_GRAPH_PARAMS) {
            slots.insert(name.clone(), i as u8);
        }
        Self { slots }
    }

    /// Returns the 0..32 slot index of parameter `name`, if declared.
    pub fn slot(&self, name: &str) -> Option<usize> {
        self.slots.get(name).map(|&s| s as usize)
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }
}

/// Resolves parameter `name` in `graph` to its slot index `0..MAX_GRAPH_PARAMS`.
pub fn resolve_param(graph: &GraphAsset, name: &str) -> Result<usize> {
    graph.param(name).ok_or_else(|| {
        Error::new(
            ErrorKind::Invalid,
            format!("animation graph has no parameter '{name}'"),
        )
    })
}

/// Applies named parameter updates to `comp` using `graph`'s declared parameter
/// slot indices.
///
/// - `ParamValue::Float(v)` writes `v` into `comp.params[slot]` (must be finite).
/// - `ParamValue::Bool(b)` writes `1.0` or `0.0` into `comp.params[slot]`.
/// - `ParamValue::Trigger` sets bit `slot` in `comp.triggers` (auto-consumed on
///   the next evaluation tick).
pub fn apply_named_params<'a>(
    graph: &GraphAsset,
    comp: &mut AnimationGraph,
    entries: impl IntoIterator<Item = (&'a str, ParamValue)>,
) -> Result<()> {
    for (name, val) in entries {
        let slot = resolve_param(graph, name)?;
        match val {
            ParamValue::Float(v) => {
                if !v.is_finite() {
                    return Err(Error::new(
                        ErrorKind::Invalid,
                        format!("animation graph parameter '{name}' must be finite"),
                    ));
                }
                comp.set_param(slot, v);
            }
            ParamValue::Bool(b) => {
                comp.set_param(slot, if b { 1.0 } else { 0.0 });
            }
            ParamValue::Trigger => {
                comp.fire_trigger(slot);
            }
        }
    }
    Ok(())
}

/// Returns the current base-layer state name of `comp` in `graph`, if valid.
pub fn state_name<'a>(graph: &'a GraphAsset, comp: &AnimationGraph) -> Option<&'a str> {
    layer_state_name(graph, 0, comp.state)
}

/// Returns the state name of layer `layer` at state index `state` in `graph`.
pub fn layer_state_name(graph: &GraphAsset, layer: usize, state: u32) -> Option<&str> {
    graph
        .layers
        .get(layer)?
        .states
        .get(state as usize)
        .map(|s| s.name.as_str())
}

/// Unified bone reference: resolves by skeleton node name (preferring unified
/// `Animation.nodes` names) or falls back to a node / skin-joint index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoneRef<'a> {
    /// Unified skeleton node name (works identically for joints and non-joint sockets).
    Name(&'a str),
    /// Direct index into `SkeletonAsset::nodes`.
    Node(u32),
    /// Index into `SkeletonAsset::skins[skin].joints`.
    SkinJoint(u32),
}

impl SkeletonAsset {
    /// Builds a `node_to_skin` mapping (`nodes.len()` entries) giving the skin
    /// joint index for each skeleton node in `skin` (`None` for non-joint nodes).
    pub fn node_to_skin(&self, skin: u32) -> Vec<Option<u16>> {
        let mut map = vec![None; self.nodes.len()];
        if let Some(s) = self.skins.get(skin as usize) {
            for (ji, &node) in s.joints.iter().enumerate() {
                if (node as usize) < map.len()
                    && let Ok(j) = u16::try_from(ji)
                {
                    map[node as usize] = Some(j);
                }
            }
        }
        map
    }

    /// Resolves a unified [`BoneRef`] to a node index in `self.nodes`.
    pub fn resolve_bone_ref(&self, skin: u32, reference: BoneRef<'_>) -> Option<u32> {
        match reference {
            BoneRef::Name(name) => self.node(name),
            BoneRef::Node(node) => ((node as usize) < self.nodes.len()).then_some(node),
            BoneRef::SkinJoint(joint) => self.joint_node(skin, joint),
        }
    }

    /// Resolves a component's `(bone_name, fallback_index)` pair into a node
    /// index. When `bone` is non-empty it is always looked up by unified node
    /// name; otherwise `fallback_index` is resolved either as a node index
    /// (`node_space == true`) or as a skin joint index (`node_space == false`).
    pub fn resolve_bone(
        &self,
        skin: u32,
        bone: &Str64,
        fallback_index: u32,
        node_space: bool,
        field: &str,
    ) -> Result<u32> {
        let name = bone.as_str();
        if !name.is_empty() {
            return self.node(name).ok_or_else(|| {
                Error::new(
                    ErrorKind::Invalid,
                    format!("{field}: bone '{name}' is not a node of the skeleton"),
                )
            });
        }
        if node_space {
            if (fallback_index as usize) < self.nodes.len() {
                Ok(fallback_index)
            } else {
                Err(Error::new(
                    ErrorKind::Invalid,
                    format!(
                        "{field} {fallback_index} is outside Animation.nodes ({} nodes)",
                        self.nodes.len()
                    ),
                ))
            }
        } else {
            self.joint_node(skin, fallback_index).ok_or_else(|| {
                Error::new(
                    ErrorKind::Invalid,
                    format!("{field} {fallback_index} is not a joint of skin {skin}"),
                )
            })
        }
    }

    /// The frame `attachment` rides in, of the model matrices `nodes` of a
    /// pose of this skeleton.
    pub fn socket(&self, skin: u32, attachment: &BoneAttachment, nodes: &[Mat4]) -> Result<Mat4> {
        let (bone, node) = (&attachment.bone, attachment.node);
        let node = self.resolve_bone(skin, bone, node, true, "og.BoneAttachment")?;
        let frame = nodes[node as usize];
        Ok(if attachment.inherit_scale {
            frame
        } else {
            orthonormalize_basis(frame)
        })
    }
}

/// Orthonormalizes the upper-left 3x3 basis of `m` while preserving its
/// translation and handedness.
///
/// Used when `BoneAttachment.inherit_scale == false` (the default) so props
/// attached to scaled rigs (such as Mixamo/FBX 0.01 cm armatures) keep their
/// true 1:1 metre scale.
pub fn orthonormalize_basis(m: Mat4) -> Mat4 {
    let x_raw = m.x_axis.truncate();
    let y_raw = m.y_axis.truncate();
    let z_raw = m.z_axis.truncate();
    let x = x_raw.try_normalize().unwrap_or(Vec3::X);
    let y = (y_raw - x * y_raw.dot(x))
        .try_normalize()
        .unwrap_or_else(|| x.any_orthonormal_vector());
    let mut z = x.cross(y);
    if z.dot(z_raw) < 0.0 {
        z = -z;
    }
    Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), m.w_axis)
}
