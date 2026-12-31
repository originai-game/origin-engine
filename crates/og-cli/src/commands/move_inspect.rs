//! `og inspect move <model> --clip <name> [--weapon <glb>] [--hand <node>]
//! [--off-hand <node>] [--root <node>] [--edge <axis>] [--no-cook]`: a
//! clip of a cooked model tracked at each 60 Hz tick
//! (`og_anim::track_move`), as the game plays it: the libraries, retargets
//! and compression of its `#anim` blob are in what is measured.
//!
//! The weapon is a GLB whose nodes say where it is held and where it cuts:
//! `blade_root`, `blade_tip`, and optionally `grip_off` (the other hand)
//! and `blade_edge` (a point off the blade on its cutting side; without it
//! `--edge`, `+z` by default, is the way the edge faces). Its origin sits
//! on `--hand`, as an entity under `og.BoneAttachment` does. Without a
//! weapon the tracked point is the hand node itself, and nothing is said
//! of turn or edge.
//!
//! Metres and degrees, model space. Facts only, each with its tick.

mod contact;

use super::vfx_inspect::resolve_asset_id;
use crate::action::subprocess::stamp_ok;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_anim::cooked::BundleAnim;
use og_anim::{HumanoidMap, MoveFacts, MoveProbe, MoveTrack, NONE, SkeletonAsset, track_move};
use og_cook::runtime::Bundle;
use og_core::glam::{Mat4, Vec3};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectMoveReq {
    /// Content ID of the cooked model whose clip is tracked.
    pub id: String,
    /// Clip name, as `og.anim.clip` takes it.
    #[serde(default)]
    pub clip: Option<String>,
    /// Check direct playback against this model's rest pose. Measurements still use the clip's own rig.
    #[serde(default)]
    pub target: Option<String>,
    /// Mark an inclusive range of 60 Hz ticks as intended blade contact (e.g. 30:48 for sheathing). All measurements remain visible.
    #[serde(default)]
    pub intentional_contact: Option<String>,
    /// Weapon GLB with `blade_root` and `blade_tip` nodes, optionally `grip_off` and `blade_edge`.
    /// The origin is the grip centre; its axis runs through `grip_off` or, without it, `blade_root`.
    /// Tests the root-to-tip segment and rigid vertices in that span against the posed skin.
    #[serde(default)]
    pub weapon: Option<String>,
    /// Node the weapon hangs from (default: the humanoid right hand).
    #[serde(default)]
    pub hand: Option<String>,
    /// Node of the other hand, measured against the weapon's `grip_off`.
    #[serde(default)]
    pub off_hand: Option<String>,
    /// Node whose translation is the move's travel (default: the first skin's first joint, `og.Skeleton.rootJoint` 0).
    #[serde(default)]
    pub root: Option<String>,
    /// The way the cutting edge faces in the weapon's frame (`+z`, `-x`, ...), unless it has a `blade_edge` node.
    #[serde(default)]
    pub edge: Option<String>,
    /// Skip incremental cook before reading the bundle.
    #[serde(default)]
    pub no_cook: bool,
}

pub struct InspectMoveAction;

impl Action for InspectMoveAction {
    type Req = InspectMoveReq;
    type Resp = Value;

    const NAME: &'static str = "inspect.move";
    const CLI_PATH: &'static str = "inspect move";
    const SUMMARY: &'static str = "Track any clip at 60 Hz: foot slip, joint limits, single-tick changes, loop seam, blade speed, strike window, palm grip, blade/forearm angle, blade vertices inside the skin and root travel";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "id",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: InspectMoveReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        let root = ctx.require_root()?;
        let weapon = req.weapon.as_deref().map(|w| ctx.resolve_caller_path(w));
        let report = inspect(root, &req, weapon.as_deref())
            .map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", e))?;
        let human = human(&report);
        Ok(ActionOutput::new(stamp_ok(report, true)).with_human(human))
    }
}

/// The markers and rigid mesh vertices of a weapon GLB, in its model frame.
struct Weapon {
    nodes: BTreeMap<String, Vec3>,
    vertices: Vec<Vec3>,
}

fn read_weapon(path: &Path) -> Result<Weapon, String> {
    let doc = gltf::Gltf::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let scene = doc
        .default_scene()
        .or_else(|| doc.scenes().next())
        .ok_or_else(|| format!("{}: the glTF has no scene", path.display()))?;
    let mut nodes = BTreeMap::new();
    let mut vertices = Vec::new();
    let mut stack: Vec<_> = scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
    while let Some((node, parent)) = stack.pop() {
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        if let Some(name) = node.name() {
            nodes.insert(name.to_string(), world.w_axis.truncate());
        }
        if let Some(mesh) = node.mesh()
            && node.skin().is_none()
        {
            for primitive in mesh.primitives() {
                let reader = primitive.reader(|b| match b.source() {
                    gltf::buffer::Source::Bin => doc.blob.as_deref(),
                    _ => None,
                });
                if let Some(positions) = reader.read_positions() {
                    // Primitives can share an accessor but draw disjoint ranges.
                    let mut used = vec![false; positions.len()];
                    if let Some(indices) = reader.read_indices() {
                        for i in indices.into_u32() {
                            let entry = used.get_mut(i as usize).ok_or_else(|| {
                                format!("{}: weapon index out of range", path.display())
                            })?;
                            *entry = true;
                        }
                    } else {
                        used.fill(true);
                    }
                    vertices.extend(
                        positions
                            .zip(used)
                            .filter(|(_, used)| *used)
                            .map(|(p, _)| world.transform_point3(Vec3::from(p))),
                    );
                }
            }
        }
        stack.extend(node.children().map(|c| (c, world)));
    }
    Ok(Weapon { nodes, vertices })
}

fn axis(text: &str) -> Result<Vec3, String> {
    Ok(match text {
        "+x" | "x" => Vec3::X,
        "-x" => -Vec3::X,
        "+y" | "y" => Vec3::Y,
        "-y" => -Vec3::Y,
        "+z" | "z" => Vec3::Z,
        "-z" => -Vec3::Z,
        _ => {
            return Err(format!(
                "--edge {text:?}: expected +x, -x, +y, -y, +z or -z"
            ));
        }
    })
}

fn node(skeleton: &SkeletonAsset, flag: &str, name: &str) -> Result<u32, String> {
    skeleton.node(name).ok_or_else(|| {
        let names: Vec<_> = skeleton.nodes.iter().map(|n| n.name.as_str()).collect();
        format!(
            "--{flag} {name:?}: the skeleton has no such node (it has {})",
            names.join(", ")
        )
    })
}

fn inspect(project: &Path, req: &InspectMoveReq, weapon: Option<&Path>) -> Result<Value, String> {
    if !req.no_cook {
        let report = og_cook::cook_project(project, &og_cook::CookOptions::default())
            .map_err(|e| e.to_string())?;
        if !report.ok() {
            return Err(format!("cook failed:\n{}", report.errors().join("\n")));
        }
    }
    let bundle = Bundle::open(&project.join("cooked")).map_err(|e| e.to_string())?;
    let id = resolve_asset_id(&bundle, &req.id)?;
    let anim = bundle
        .load_animation(&id)
        .map_err(|e| format!("`{id}` has no animation: {e}"))?;
    let names = || {
        let names: Vec<_> = anim.clips.iter().map(|c| c.name.as_str()).collect();
        names.join(", ")
    };
    let clip_name = req
        .clip
        .as_deref()
        .ok_or_else(|| format!("--clip is required; `{id}` has {}", names()))?;
    let clip = anim
        .clip(clip_name)
        .ok_or_else(|| format!("`{id}` has no clip {clip_name:?}; it has {}", names()))?;
    let s = &anim.skeleton;
    if let Some(target) = &req.target {
        let target_id = resolve_asset_id(&bundle, target)?;
        let dest = bundle
            .load_animation(&target_id)
            .map_err(|e| e.to_string())?;
        let nodes = clip
            .channels
            .iter()
            .filter(|c| {
                matches!(
                    c.path,
                    og_anim::ChannelPath::Translation
                        | og_anim::ChannelPath::Rotation
                        | og_anim::ChannelPath::Scale
                )
            })
            .map(|c| c.node);
        let target = &dest.skeleton;
        og_cook::cook::anim::check_rest(
            (
                s,
                s.skins.iter().flat_map(|skin| skin.joints.iter().copied()),
            ),
            (
                target,
                target
                    .skins
                    .iter()
                    .flat_map(|skin| skin.joints.iter().copied()),
            ),
            nodes,
        )
        .map_err(|e| format!("clip '{clip_name}' from '{id}' against '{target_id}': {e}"))?;
    }
    let map = HumanoidMap::detect(s);
    let hand = match &req.hand {
        Some(name) => node(s, "hand", name)?,
        None if weapon.is_some() => map
            .node("rightHand")
            .ok_or("no humanoid right hand was found; name the node with --hand")?,
        None => map
            .node("rightHand")
            .or_else(|| map.node("leftHand"))
            .unwrap_or(NONE),
    };
    let root = match &req.root {
        Some(name) => node(s, "root", name)?,
        None => s
            .joint_node(0, 0)
            .or_else(|| {
                s.nodes
                    .iter()
                    .position(|n| n.parent == NONE)
                    .map(|i| i as u32)
            })
            .unwrap_or(NONE),
    };
    let mut probe = MoveProbe::humanoid(&map, hand, root);
    probe.blade = [Vec3::ZERO; 2];
    probe.edge = Vec3::ZERO;
    let mut held = Value::Null;
    let mut contacts = Vec::new();
    let track = if let Some(path) = weapon {
        let Weapon {
            nodes,
            mut vertices,
        } = read_weapon(path)?;
        let point = |name: &str| {
            nodes
                .get(name)
                .copied()
                .ok_or_else(|| format!("{}: no node named `{name}`", path.display()))
        };
        probe.blade = [point("blade_root")?, point("blade_tip")?];
        let along = (probe.blade[1] - probe.blade[0]).normalize_or_zero();
        if along == Vec3::ZERO {
            return Err("blade_root and blade_tip must be distinct points".into());
        }
        let facing = match (nodes.get("blade_edge"), &req.edge) {
            (Some(p), None) => *p - probe.blade[0],
            (_, edge) => axis(edge.as_deref().unwrap_or("+z"))?,
        };
        // The edge is across the blade.
        probe.edge = (facing - along * facing.dot(along)).normalize_or_zero();
        if probe.edge == Vec3::ZERO {
            return Err("the edge runs along the blade; name another axis with --edge".into());
        }
        if let Some(name) = &req.off_hand {
            probe.off_hand = Some((node(s, "off-hand", name)?, point("grip_off")?));
        }
        contact::retain_blade(&mut vertices, probe.blade);
        let axis_point = nodes
            .get("grip_off")
            .copied()
            .filter(|p| *p != Vec3::ZERO)
            .unwrap_or(probe.blade[0]);
        let model = (!anim.skin_streams.is_empty())
            .then(|| bundle.load_model(&id))
            .transpose()
            .map_err(|e| e.to_string())?;
        let body = model
            .as_ref()
            .map(|m| contact::body(&anim, m, &probe))
            .unwrap_or_default();
        held = json!({
            "bladeRoot": probe.blade[0].to_array(),
            "bladeTip": probe.blade[1].to_array(),
            "bladeVertices": vertices.len(),
            "gripAxisPoint": axis_point.to_array(),
            "edge": probe.edge.to_array(),
            "gripOff": probe.off_hand.map(|(_, p)| p.to_array()),
        });
        og_anim::track_move_with_pose(s, clip, &probe, |pose, transforms| {
            contacts.push(contact::measure(
                s, &probe, axis_point, &vertices, &body, pose, transforms,
            ));
        })
    } else if req.off_hand.is_some() || req.edge.is_some() || req.intentional_contact.is_some() {
        return Err("--off-hand, --edge and --intentional-contact require a --weapon".into());
    } else {
        track_move(s, clip, &probe)
    };
    let facts = track.facts();
    let name = |n: u32| (n != NONE).then(|| s.nodes[n as usize].name.as_str());
    let rig = json!({
        "scheme": map.scheme,
        "hand": name(probe.hand),
        "offHand": probe.off_hand.and_then(|(n, _)| name(n)),
        "root": name(probe.root),
        "feet": probe.feet.map(name),
    });
    let mut result = report(&id, clip_name, clip, rig, held, &probe, &track, &facts);
    if weapon.is_some() {
        contact::report(&mut result, contacts);
        if let Some(range) = &req.intentional_contact {
            let (start, end) = range
                .split_once(':')
                .and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?)))
                .filter(|&(a, b)| a <= b && b < track.ticks.len())
                .ok_or(
                    "--intentional-contact needs START:END inclusive within the clip at 60 Hz",
                )?;
            result["intentionalContact"] = json!([start, end]);
            for tick in start..=end {
                result["perTick"][tick]["intentionalContact"] = json!(true);
            }
        }
    }
    let grip = og_cook::cook::anim::authored_grip(project, &id, clip_name)?
        .map(|(name, turns)| node(s, "weapon.node", &name).map(|n| (n, turns)))
        .transpose()?;
    result["pose"] = pose_facts(s, &map, clip, root, grip);
    Ok(result)
}

// Keep the extra all-bone pass out of model cooking. Compare local frames
// so a moving parent does not register as a jump on every descendant.
fn pose_facts(
    s: &SkeletonAsset,
    map: &HumanoidMap,
    clip: &og_anim::ClipAsset,
    root: u32,
    grip: Option<(u32, Vec<og_core::glam::Quat>)>,
) -> Value {
    let bind = og_anim::bind(s, clip);
    let rest = s.rest_pose();
    let limits = map.joint_limits(&s.model_space(&rest));
    let mut pose = og_anim::Pose::rest(s);
    let mut start = rest.clone();
    let mut previous = rest.clone();
    let mut excess = BTreeMap::<usize, (f32, u32)>::new();
    let mut peaks = BTreeMap::<&str, (f32, u32, usize)>::new();
    let angle = |a: og_core::glam::Quat, b: og_core::glam::Quat| {
        let delta = a.conjugate() * b;
        2. * delta.xyz().length().atan2(delta.w.abs()).to_degrees()
    };
    let end = (f64::from(clip.duration) * f64::from(og_anim::MOVE_RATE)).round() as u32;
    let end = end.max(u32::from(clip.duration > 0.));
    for tick in 0..=end {
        pose.nodes.copy_from_slice(&rest);
        og_anim::sample(
            s,
            clip,
            &bind,
            if tick == end {
                clip.duration
            } else {
                tick as f32 / og_anim::MOVE_RATE
            },
            NONE,
            &mut pose,
        );
        if tick == 0 {
            start.copy_from_slice(&pose.nodes);
        }
        if let Some((node, turns)) = &grip
            && let Some(&target) = turns.get(tick as usize)
        {
            let i = *node as usize;
            let error = angle(target, s.model_space(&pose.nodes)[i].rotation);
            let peak = peaks
                .entry("gripDeviationDegrees")
                .or_insert((error, tick, i));
            if error > peak.0 {
                *peak = (error, tick, i);
            }
        }
        for (i, p) in pose.nodes.iter().enumerate() {
            let mut peak = |kind, value: f32| {
                let slot = peaks.entry(kind).or_insert((value, tick, i));
                if value > slot.0 {
                    *slot = (value, tick, i);
                }
            };
            if let Some(l) = limits.get(&(i as u32)) {
                let d = angle(p.rotation, l.clamp(rest[i].rotation, p.rotation));
                // Ignore floating-point noise from the decomposition.
                if d > 0.001 {
                    let slot = excess.entry(i).or_default();
                    if d > slot.0 {
                        *slot = (d, tick);
                    }
                }
            }
            if tick > 0 {
                peak("stepDegrees", angle(previous[i].rotation, p.rotation));
                peak(
                    "stepMetres",
                    previous[i].translation.distance(p.translation),
                );
            }
            if tick == end {
                peak("seamDegrees", angle(start[i].rotation, p.rotation));
                peak(
                    if i as u32 == root {
                        "rootTravelMetres"
                    } else {
                        "seamMetres"
                    },
                    start[i].translation.distance(p.translation),
                );
            }
        }
        previous.copy_from_slice(&pose.nodes);
    }
    let point =
        |value: f32, tick: u32, i: usize| json!({"bone":s.nodes[i].name,"tick":tick,"value":value});
    let mut facts = json!({"limitsMeasured":limits.len(),"limitExcessDegrees":excess.into_iter().map(|(i,(v,t))|point(v,t,i)).collect::<Vec<_>>()});
    for (kind, (v, t, i)) in peaks {
        facts[kind] = point(v, t, i);
    }
    facts
}

#[allow(clippy::too_many_arguments)]
fn report(
    id: &str,
    name: &str,
    clip: &og_anim::ClipAsset,
    rig: Value,
    weapon: Value,
    probe: &MoveProbe,
    track: &MoveTrack,
    f: &MoveFacts,
) -> Value {
    let bladed = !weapon.is_null();
    let tracked = probe.hand != NONE;
    let sides = ["left", "right"];
    let mut notes = Vec::new();
    let feet: Vec<Value> = (0..2)
        .filter(|&k| probe.feet[k] != NONE)
        .map(|k| {
            let foot = f.feet[k];
            let name = rig["feet"][k].as_str().unwrap_or(sides[k]);
            // 5 mm, a plant's own height tolerance. A clip made in place has
            // no root travel to hold.
            if !clip.in_place() && foot.slip_in_place > foot.slip + 0.005 {
                notes.push(format!(
                    "with rootMotion \"off\" the root `{}` is held in place and `{name}` slides {:.1} mm while planted; as the clip travels it stays within {:.1} mm",
                    rig["root"].as_str().unwrap_or(""),
                    foot.slip_in_place * 1000.0,
                    foot.slip * 1000.0
                ));
            } else if !clip.in_place() && foot.slip > foot.slip_in_place + 0.005 {
                notes.push(format!(
                    "as the clip travels `{name}` slides {:.1} mm while planted; with rootMotion \"off\" it stays within {:.1} mm",
                    foot.slip * 1000.0,
                    foot.slip_in_place * 1000.0
                ));
            }
            json!({"name": name, "planted": foot.planted, "slip": foot.slip, "slipTick":foot.slip_tick, "slipInPlace": foot.slip_in_place,"slipInPlaceTick":foot.slip_in_place_tick})
        })
        .collect();
    let arms: Vec<Value> = (0..2)
        .filter(|&k| probe.arms[k][..3].iter().all(|&n| n != NONE))
        .map(|k| {
            let arm = f.arms[k];
            json!({"side": sides[k], "elbowFlips": arm.elbow_flips, "wristPeak": arm.wrist_peak, "wristPeakTick": arm.wrist_peak_tick})
        })
        .collect();
    let per_tick: Vec<Value> = track
        .ticks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let mut row = json!({
                "tick": i,
                "hand": tracked.then_some(t.hand.to_array()),
                "handRotation": tracked.then_some(t.hand_rotation.to_array()),
                "tip": tracked.then_some(t.blade_tip.to_array()),
                "tipSpeed": tracked.then_some(t.tip_speed),
                "feet": t.feet.map(|p| p.to_array()),
                "planted": t.planted,
                "root": t.root.to_array(),
                "wrist": t.wrist,
            });
            if bladed {
                row["bladeRoot"] = json!(t.blade_root.to_array());
                row["edge"] = json!(t.edge.to_array());
                row["thrust"] = json!(t.thrust);
                row["turn"] = json!(t.turn);
                row["edgeOff"] = json!(t.edge_off);
            }
            if probe.off_hand.is_some() {
                row["offHand"] = json!(t.off_hand);
            }
            row
        })
        .collect();
    json!({
        "id": id,
        "clip": name,
        "duration": clip.duration,
        "rate": og_anim::MOVE_RATE,
        "ticks": f.ticks,
        "rig": rig,
        "weapon": weapon,
        "tipSpeed": tracked.then(|| json!({"peak": f.tip_speed_peak, "tick": f.tip_speed_peak_tick})),
        "turn": bladed.then(|| json!({"peak": f.turn_peak, "tick": f.turn_peak_tick, "change": f.turn_change, "changeTick": f.turn_change_tick})),
        "window": f.window,
        "windowEdgeOff": (bladed && f.window.is_some()).then_some(f.window_edge_off),
        "thrust": (bladed && f.thrust_window.is_some()).then(|| json!({"peak": f.thrust_peak, "tick": f.thrust_peak_tick, "window": f.thrust_window})),
        "still": f.still,
        "offHand": probe.off_hand.map(|_| json!({"peak": f.off_hand_peak, "tick": f.off_hand_peak_tick})),
        "feet": feet,
        "arms": arms,
        "root": {"peak": f.root_peak, "net": f.root_net},
        "loops": f.loops,
        "notes": notes,
        "perTick": per_tick,
    })
}

fn human(v: &Value) -> String {
    let n = |x: &Value| x.as_f64().unwrap_or(0.0);
    let mut out = String::new();
    let _ = writeln!(
        out,
        "move: {} `{}`, {} ticks at {} Hz",
        v["id"].as_str().unwrap_or(""),
        v["clip"].as_str().unwrap_or(""),
        v["ticks"],
        v["rate"]
    );
    let rig = &v["rig"];
    let _ = writeln!(
        out,
        "  rig: {} names, hand {}, off hand {}, root {}",
        rig["scheme"].as_str().unwrap_or(""),
        rig["hand"],
        rig["offHand"],
        rig["root"]
    );
    if !v["tipSpeed"].is_null() {
        let _ = writeln!(
            out,
            "  tip speed: peak {:.2} m/s at tick {}",
            n(&v["tipSpeed"]["peak"]),
            v["tipSpeed"]["tick"]
        );
    }
    if let Some(w) = v["window"].as_array() {
        let _ = write!(
            out,
            "  window (tip above half its peak): ticks {}..={}",
            w[0], w[1]
        );
        if !v["windowEdgeOff"].is_null() {
            let _ = write!(
                out,
                ", edge {:.1}° off the cut (0 edge first, 90 flat, 180 back first)",
                n(&v["windowEdgeOff"])
            );
        }
        out.push('\n');
    }
    let thrust = &v["thrust"];
    if !thrust.is_null() {
        let _ = writeln!(
            out,
            "  point first: peak {:.2} m/s at tick {}, above half of it over ticks {}..={}",
            n(&thrust["peak"]),
            thrust["tick"],
            thrust["window"][0],
            thrust["window"][1]
        );
    }
    let turn = &v["turn"];
    if !turn.is_null() {
        let _ = writeln!(
            out,
            "  turn: peak {:.1}°/tick at tick {}, largest change between ticks {:.1}° at tick {}",
            n(&turn["peak"]),
            turn["tick"],
            n(&turn["change"]),
            turn["changeTick"]
        );
    }
    let still: Vec<String> = v["still"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| format!("{}..={}", r[0], r[1]))
        .collect();
    if !still.is_empty() {
        let _ = writeln!(out, "  tip still mid-move: ticks {}", still.join(", "));
    }
    if !v["offHand"].is_null() {
        let _ = writeln!(
            out,
            "  off hand: at most {:.1} mm from grip_off, at tick {}",
            n(&v["offHand"]["peak"]) * 1000.0,
            v["offHand"]["tick"]
        );
    }
    if !v["weapon"].is_null() {
        if let Some(range) = v.get("intentionalContact") {
            let _ = writeln!(
                out,
                "  intended blade contact: ticks {}..={} (included in measurements)",
                range[0], range[1]
            );
        }
        contact::human(v, &mut out);
    }
    for foot in v["feet"].as_array().into_iter().flatten() {
        let _ = writeln!(
            out,
            "  foot {}: planted {} ticks, slip {:.1} mm at tick {} as the clip travels, {:.1} mm at tick {} with the root held",
            foot["name"].as_str().unwrap_or(""),
            foot["planted"],
            n(&foot["slip"]) * 1000.0,
            foot["slipTick"],
            n(&foot["slipInPlace"]) * 1000.0,
            foot["slipInPlaceTick"]
        );
    }
    let pose = &v["pose"];
    let _ = writeln!(
        out,
        "  humanoid limits measured: {}",
        pose["limitsMeasured"]
    );
    for p in pose["limitExcessDegrees"].as_array().into_iter().flatten() {
        let _ = writeln!(
            out,
            "  limit excess: {} {:.3}° at tick {}",
            p["bone"],
            n(&p["value"]),
            p["tick"]
        );
    }
    for (key, label, unit) in [
        (
            "gripDeviationDegrees",
            "grip deviation from authored rotation",
            "°",
        ),
        ("stepDegrees", "single tick", "°"),
        ("stepMetres", "single tick", " m"),
        ("seamDegrees", "loop seam to tick 0", "°"),
        ("seamMetres", "loop seam to tick 0", " m"),
        ("rootTravelMetres", "root displacement", " m"),
    ] {
        if let Some(p) = pose.get(key) {
            let _ = writeln!(
                out,
                "  {label}: {} {:.5}{unit} at tick {}",
                p["bone"],
                n(&p["value"]),
                p["tick"]
            );
        }
    }
    for arm in v["arms"].as_array().into_iter().flatten() {
        let _ = writeln!(
            out,
            "  {} arm: {} elbow flips, wrist bent at most {:.1}° at tick {}",
            arm["side"].as_str().unwrap_or(""),
            arm["elbowFlips"],
            n(&arm["wristPeak"]),
            arm["wristPeakTick"]
        );
    }
    let _ = writeln!(
        out,
        "  root travel: at most {:.3} m, ends {:.3} m away; ends as it began: {}",
        n(&v["root"]["peak"]),
        n(&v["root"]["net"]),
        v["loops"]
    );
    for note in v["notes"].as_array().into_iter().flatten() {
        let _ = writeln!(out, "  note: {}", note.as_str().unwrap_or(""));
    }
    out.push_str("  --json adds perTick: hand, handRotation, tip, tipSpeed, thrust, turn, edge, edgeOff, offHand, feet, planted, root, wrist\n");
    out
}
